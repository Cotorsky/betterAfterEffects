//! Read effect controls and check whether a source layer is present. All successful checkouts
//! are checked in, including malformed and unsupported values.
use super::{TAG, ae};
#[derive(Clone)]
pub struct Plan {
    pub args: [f32; 128],
    pub scratch: usize,
    pub passes: u32,
    pub table: Option<std::sync::Arc<[u64]>>,
}
impl Plan {
    pub fn new() -> Self {
        Self {
            args: [0.; 128],
            scratch: 0,
            passes: 1,
            table: None,
        }
    }
}
struct Controls<'a>(&'a ae::PF_InData);
impl Controls<'_> {
    fn values(&self, index: i32, expected: i32) -> Option<[f32; 3]> {
        let d = self.0;
        let get = d.inter.checkout_param?;
        let done = d.inter.checkin_param?;
        // SAFETY: index is selected from this exact build's recorded parameter
        // layout. The host owns any pointers embedded in the checked-out value.
        unsafe {
            let mut p: ae::PF_ParamDef = std::mem::zeroed();
            if get(
                d.effect_ref,
                index,
                d.current_time,
                d.time_step,
                d.time_scale,
                &mut p,
            ) != 0
            {
                return None;
            }
            let v = if p.param_type != expected {
                None
            } else {
                match expected {
                    ae::PF_Param_LAYER => Some([
                        if p.u.ld.data.is_null() && p.u.ld.width == 0 && p.u.ld.height == 0 {
                            0.
                        } else {
                            1.
                        },
                        0.,
                        0.,
                    ]),
                    1 => Some([p.u.sd.value as f32, 0., 0.]),
                    2 => Some([p.u.fd.value as f32 / 65536., 0., 0.]),
                    3 => Some([p.u.ad.value as f32 / 65536., 0., 0.]),
                    4 => Some([if p.u.bd.value != 0 { 1. } else { 0. }, 0., 0.]),
                    5 => {
                        let c = p.u.cd.value;
                        Some([c.red, c.green, c.blue].map(|v| f32::from(v) / 255.))
                    }
                    6 => Some([
                        p.u.td.x_value as f32 / 65536.,
                        p.u.td.y_value as f32 / 65536.,
                        0.,
                    ]),
                    7 => Some([p.u.pd.value as f32, 0., 0.]),
                    10 => Some([p.u.fs_d.value as f32, 0., 0.]),
                    _ => None,
                }
            };
            if done(d.effect_ref, &mut p) != 0 {
                return None;
            }
            v.filter(|v| v.iter().all(|x| x.is_finite()))
        }
    }
    fn scalar(&self, i: i32, k: i32) -> Option<f32> {
        Some(self.values(i, k)?[0])
    }
    fn point(&self, i: i32) -> Option<[f32; 2]> {
        let p = self.values(i, 6)?;
        Some([p[0], p[1]])
    }
    fn color(&self, i: i32) -> Option<[f32; 3]> {
        self.values(i, 5)
    }
    fn check(&self, i: i32) -> Option<bool> {
        Some(self.scalar(i, 4)? != 0.)
    }
    fn choice(&self, i: i32) -> Option<i32> {
        Some(self.scalar(i, 7)? as i32)
    }
    fn slider(&self, i: i32) -> Option<f32> {
        self.scalar(i, 10)
    }
}
fn whole_angle(raw: f32) -> f64 {
    f64::from(raw).floor()
}
fn rotated_start(w: i32, h: i32) -> f32 {
    let side = f64::from(w).hypot(f64::from(h)) as i32 + 5;
    ((side % 32) - (side / 2)) as f32
}
fn blur_pass(value: f32, reps: u32, pass: u32) -> (f32, f32) {
    let extent = value.round() + 1.;
    let smooth = if pass < 2 {
        extent
    } else {
        extent.powf((reps + 1 - pass) as f32 / reps as f32)
    };
    let radius = (smooth - 0.00001).floor().max(0.);
    (
        radius,
        if pass < 2 {
            4. / (extent * extent)
        } else {
            0.5 / (smooth * smooth)
        },
    )
}
pub fn plan(d: &ae::PF_InData, bits: i32) -> Option<Plan> {
    if !matches!(bits, 8 | 16)
        || !(1..=32768).contains(&d.width)
        || !(1..=32768).contains(&d.height)
        || d.field != 0
        || d.downsample_x.num <= 0
        || d.downsample_x.den == 0
        || d.downsample_x.num != d.downsample_y.num
        || d.downsample_x.den != d.downsample_y.den
        || d.pixel_aspect_ratio.num != d.pixel_aspect_ratio.den as i32
    {
        return None;
    }
    let c = Controls(d);
    let mut p = Plan::new();
    match TAG {
        "yy" => {
            let a = c.point(1)?;
            let b = c.point(4)?;
            let shape = c.choice(11)?;
            let mode = c.choice(13)?;
            let mid = c.slider(7)? * 0.01;
            let inv = c.check(9)?;
            if c.slider(10)? != 0.
                || !matches!(mode, 2..=6 | 12)
                || !matches!(shape, 1 | 2 | 4)
                || c.choice(12)? != 1
                || !c.check(14)?
                || !(0.05..=0.95).contains(&mid)
                || a == b
                || (inv && (shape != 1 || (mid - 0.5).abs() > 1e-6))
            {
                return None;
            }
            let c0 = c.color(2)?;
            let c1 = c.color(5)?;
            let opacity = [c.slider(3)?, c.slider(6)?, c.slider(8)?];
            if opacity.iter().any(|v| *v != 100.) {
                return None;
            }
            p.args[..4].copy_from_slice(&[a[0], a[1], b[0] - a[0], b[1] - a[1]]);
            p.args[4..8].copy_from_slice(&[
                mid,
                if inv { 1. } else { 0. },
                shape as f32,
                mode as f32,
            ]);
            p.args[8..11].copy_from_slice(&c0);
            p.args[12..15].copy_from_slice(&c1);
        }
        "sort" => {
            // Only the unrotated scan, original resolution and no secondary source.
            if d.width <= 1
                || d.width > 4096
                || d.downsample_x.num != d.downsample_x.den as i32
                || c.slider(4)? != 0.
                || c.slider(5)? != 100.
                || c.slider(6)? != 100.
                || c.scalar(12, 3)? != 90.
                || c.scalar(15, 1)? != 1.
                || c.slider(16)? != 100.
                || c.slider(17)? != 0.
                || c.slider(18)? != 0.
                || c.scalar(19, 3)? != 0.
                || c.slider(21)? != 0.
                || c.slider(22)? != 0.
                || c.slider(23)? != 0.
                || c.choice(26)? != 1
                || c.scalar(3, ae::PF_Param_LAYER)? != 0.
            {
                return None;
            }
            let tone = c.choice(9)?;
            let trig = c.choice(10)?;
            let cmp = c.choice(11)?;
            let cut = c.slider(13)?;
            if !matches!(tone, 1 | 2)
                || !matches!(trig, 1..=7)
                || !matches!(cmp, 1..=6 | 8)
                || !(0.0..=1.).contains(&cut)
            {
                return None;
            }
            p.args[..6].copy_from_slice(&[
                cut,
                trig as f32,
                cmp as f32,
                if c.check(14)? { 1. } else { 0. },
                tone as f32,
                if c.check(27)? { 1. } else { 0. },
            ]);
        }
        "rgb" => {
            if d.downsample_x.num != d.downsample_x.den as i32
                || c.slider(4)? != 0.
                || c.slider(5)? != 0.
                || c.check(14)?
                || c.check(17)?
                || c.check(20)?
                || c.check(23)?
                || c.choice(26)? != 1
                || c.check(27)?
                || !c.check(28)?
            {
                return None;
            }
            let r = c.slider(2)?;
            let reps = c.scalar(3, 1)? as u32;
            let style = c.choice(1)?;
            let mut sizes = [
                r + c.slider(11)?,
                r + c.slider(7)?,
                r + c.slider(8)?,
                r + c.slider(9)?,
            ];
            if c.check(10)? {
                sizes[0] = sizes[1].max(sizes[2]).max(sizes[3])
            }
            if !matches!(style, 1 | 2)
                || !(1..=4).contains(&reps)
                || sizes.iter().any(|v| !(0.0..=96.0).contains(v))
                || sizes.iter().all(|x| *x < 1.)
            {
                return None;
            }
            p.args[0] = style as f32;
            p.passes = reps + 1;
            p.scratch = 48;
            p.args[1] = p.passes as f32;
            for (j, v) in sizes.into_iter().enumerate() {
                for pass in 0..p.passes {
                    let (radius, weight) = blur_pass(v, reps, pass);
                    p.args[4 + pass as usize * 4 + j] = radius;
                    p.args[32 + pass as usize * 4 + j] = weight;
                }
            }
        }
        "efx" => {
            let center = c.point(1)?;
            let axis = c.choice(2)?;
            let curve = c.choice(3)?.max(1);
            let intensity = c.slider(4)?;
            let show = c.choice(5)?.max(1);
            if d.downsample_x.num != d.downsample_x.den as i32
                || !matches!(axis, 0..=3)
                || !matches!(curve, 1..=3)
                || !matches!(show, 1 | 4 | 5)
                || intensity.abs() > 100.
                || intensity == 0.
                || center[0] < 0.
                || center[1] < 0.
                || center[0] > d.width as f32
                || center[1] > d.height as f32
            {
                return None;
            }
            if curve != 1 && (center[0] * 2. != d.width as f32 || center[1] * 2. != d.height as f32)
            {
                return None;
            }
            p.args[..7].copy_from_slice(&[
                center[0].trunc(),
                center[1].trunc(),
                axis as f32,
                curve as f32,
                intensity,
                show as f32,
                d.width as f32,
            ]);
            p.args[7] = d.height as f32;
        }
        "db" => {
            let view = c.choice(1)?;
            let threshold = c.slider(2)?;
            let radius = c.slider(4)?;
            let shift = c.slider(7)?;
            if d.downsample_x.num != d.downsample_x.den as i32
                || view != 1
                || !(30.0..=70.).contains(&threshold)
                || c.slider(3)? != 0.
                || !(0.0..=32.).contains(&radius)
                || c.slider(5)? != 100.
                || !(0.0..=16.).contains(&shift)
                || c.slider(8)? != 100.
                || c.scalar(9, 1)? != 0.
                || c.slider(12)? != 0.
                || c.scalar(14, 1)? != 0.
                || (shift > 0. && bits != 16)
                || radius + shift == 0.
            {
                return None;
            }
            p.args[..4].copy_from_slice(&[
                if shift > 0. { 10. } else { 0. },
                threshold,
                radius,
                shift,
            ]);
            p.scratch = 48;
            p.passes = 4;
        }
        "kira" => {
            let channel = c.choice(1)?;
            let mode = c.choice(2)?;
            let blend = c.choice(3)?;
            let strength = c.scalar(6, 1)?;
            let opacity = c.scalar(8, 1)?;
            let original = c.scalar(9, 1)?;
            let vert = c.scalar(10, 1)?;
            let horiz = c.scalar(16, 1)?;
            if d.downsample_x.num != d.downsample_x.den as i32
                || (bits == 8 && blend == 3)
                || !matches!(channel, 1 | 2 | 4)
                || !matches!(mode, 1..=3)
                || !matches!(blend, 1..=3)
                || c.check(4)?
                || c.slider(7)? != 0.
                || c.check(13)?
                || c.check(19)?
                || c.scalar(22, 1)? != 0.
                || c.scalar(28, 1)? != 0.
                || c.scalar(34, 1)? != 0.
                || c.scalar(40, 3)? != 0.
                || !(0.0..=1000.).contains(&strength)
                || !(0.0..=500.).contains(&opacity)
                || !matches!(original, 0. | 100.)
                || !(0.0..=200.).contains(&vert)
                || !(0.0..=200.).contains(&horiz)
                || vert + horiz < 3.
            {
                return None;
            }
            p.args[..8].copy_from_slice(&[
                channel as f32,
                mode as f32,
                strength / 100.,
                opacity / 100.,
                original / 100.,
                vert,
                horiz,
                c.slider(5)?,
            ]);
            if blend == 3 && (p.args[7] != 1. || (channel == 1 && original != 100.)) {
                return None;
            }
            if channel == 1 && blend == 3 && (c.color(11)? != [1.; 3] || c.color(17)? != [1.; 3]) {
                return None;
            }
            p.args[11] = blend as f32;
            p.args[8..11].copy_from_slice(&c.color(11)?);
            p.args[12..15].copy_from_slice(&c.color(17)?);
            p.scratch = 4;
            p.passes = 2;
        }
        "dir" => {
            if d.downsample_x.num != d.downsample_x.den as i32
                || c.scalar(3, 2)? != 0.
                || c.scalar(6, 1)? != 0.
                || c.scalar(7, 2)? != 0.
                || c.scalar(11, 1)? != 0.
                || c.scalar(12, 2)? != 0.
                || c.scalar(15, 2)? != 0.
                || c.choice(16)? == 3
            {
                return None;
            }
            // OLM treats PF_Fixed angles as signed whole degrees.
            // Flooring is important on the negative side of a keyframe.
            let angle = whole_angle(c.scalar(1, 3)?);
            let strength = [c.scalar(5, 1)?, c.scalar(10, 1)?];
            let brightness = c.slider(2)?;
            if !(0.0..=4.).contains(&brightness)
                || strength.iter().any(|v| !(0.0..=512.).contains(v))
                || strength[0].max(strength[1]) < 3.
            {
                return None;
            }
            let (sine, cosine) = angle.to_radians().sin_cos();
            let axial = angle.rem_euclid(90.) == 0.;
            let (u, v) = if axial {
                (cosine.round(), sine.round())
            } else {
                (cosine, sine)
            };
            p.args[..6].copy_from_slice(&[
                u as f32,
                v as f32,
                strength[0],
                strength[1],
                brightness,
                if axial { 1. } else { 0. },
            ]);
            if !axial {
                if strength[0] + strength[1] > 256. {
                    return None;
                }
                // The source only filters complete 32-column tiles on the
                // rotated surface. The remaining edge is sampled unfiltered.
                p.args[8] = rotated_start(d.width, d.height);
                p.passes = 3;
                p.scratch = 32;
            }
        }
        "g" => {
            if c.check(18)?
                || c.check(40)?
                || c.check(157)?
                || d.downsample_x.num != d.downsample_x.den as i32
            {
                return None;
            }
            let (basic, noise, warp, split) =
                (c.check(2)?, c.check(171)?, c.check(181)?, c.check(187)?);
            let noise = noise && c.scalar(178, 2)? != 0.;
            let warp = warp && c.slider(183)? != 0.;
            if split {
                if basic || noise || warp {
                    return None;
                }
                for (k, start) in [189, 197, 205].into_iter().enumerate() {
                    if c.check(start + 2)?
                        || c.check(start + 3)?
                        || c.check(start + 4)?
                        || c.check(start + 5)?
                    {
                        return None;
                    }
                    for j in 0..=1 {
                        let z = c.slider(start + j)?;
                        if z.abs() > 16384. || z.fract() != 0. {
                            return None;
                        }
                        p.args[1 + 2 * k + j as usize] = z;
                    }
                }
                p.args[0] = 1.;
            } else if !basic && !noise && !warp {
                p.args[0] = 2.;
            } else {
                if bits != 16 || basic && (noise || warp || c.choice(15)? != 3) {
                    return None;
                }
                p.args[0] = if basic { 3. } else { 4. };
                if basic {
                    for i in [3, 4, 5, 6, 8, 9, 10, 11, 12, 13] {
                        p.args[i as usize] = c.slider(i)?;
                    }
                } else {
                    if noise {
                        if c.color(177)? != [1.; 3] {
                            return None;
                        }
                        p.args[1] = 1.;
                        for (i, k) in [(172, 10), (173, 2), (174, 10), (175, 2), (176, 2), (178, 2)]
                        {
                            p.args[(i - 169) as usize] = c.scalar(i, k)?;
                        }
                    }
                    if warp {
                        p.args[2] = 1.;
                        for i in 182..=184 {
                            p.args[(i - 169) as usize] = c.slider(i)?;
                        }
                    }
                }
                p.scratch = 8;
            }
        }
        _ => return None,
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blur_keeps_channel_radii_and_pass_count() {
        assert_eq!(blur_pass(0., 3, 2).0, 0.);
        assert_eq!(blur_pass(5., 3, 2).0, 3.);
        assert_eq!(blur_pass(5., 3, 3).0, 1.);
        assert_eq!(blur_pass(8., 2, 2).0, 2.);
        assert_eq!(blur_pass(15., 3, 2).0, 6.);
        assert_eq!(blur_pass(15., 3, 3).0, 2.);
        for r in 0..=96 {
            for reps in 1..=4 {
                for pass in 0..=reps {
                    let (reach, weight) = blur_pass(r as f32, reps, pass);
                    assert!(reach >= 0. && reach <= r as f32 && weight.is_finite() && weight > 0.);
                    if pass < 2 {
                        assert_eq!(reach, r as f32)
                    }
                }
            }
        }
    }
    #[test]
    fn fraction_uses_the_original_signed_degrees() {
        assert_eq!(whole_angle(-28.1667), -29.0);
        assert_eq!(whole_angle(-0.5), -1.0);
        assert_eq!(whole_angle(21.5), 21.0);
        assert_eq!(whole_angle(90.0), 90.0);
    }
    #[test]
    fn rotation_preserves_the_incomplete_edge_tile() {
        assert_eq!(rotated_start(320, 180), -166.);
        assert_eq!(rotated_start(720, 720), -480.);
        assert_eq!(rotated_start(1920, 1080), -1072.);
        assert_eq!(rotated_start(3840, 2160), -2179.);
    }
    #[test]
    fn unsupported_formats_do_not_checkout_or_dispatch() {
        // SAFETY: a synthetic host with absent callbacks and no owned pointers.
        let mut d: ae::PF_InData = unsafe { std::mem::zeroed() };
        d.width = 128;
        d.height = 72;
        d.downsample_x.num = 1;
        d.downsample_x.den = 1;
        d.downsample_y = d.downsample_x;
        d.pixel_aspect_ratio.num = 1;
        d.pixel_aspect_ratio.den = 1;
        assert!(plan(&d, 32).is_none());
        d.downsample_y.den = 2;
        assert!(plan(&d, 16).is_none());
        d.downsample_y = d.downsample_x;
        assert!(plan(&d, 8).is_none());
    }
}
