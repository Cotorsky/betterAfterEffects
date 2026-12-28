//! A native approximation of the calibrated opaque aperture experiment.
//! Only the verified Bokeh parameter ABI is accepted. A miss runs the
//! original instance, with its untouched input and original controls.
use super::{Depth, FrameContext, Module, ParamValue, Path, When, World};
use std::cell::RefCell;
use std::time::Instant;
mod driver;

const BUILD: &str = "fc975b0462db15729e04f2769a0f13743d695487ff23ddac8a4e3c435b94c688";
const IDS: [u32; 27] = [
    3, 4, 5, 6, 12, 7, 8, 9, 10, 26, 11, 13, 14, 15, 16, 17, 19, 27, 28, 31, 32, 20, 23, 25, 29,
    30, 24,
];
fn trace() -> bool {
    std::env::var_os("BAE_CUDA_BOKEH_TRACE").is_some()
}
pub(super) fn eligible(path: &Path, module: &Module) -> bool {
    if module.descriptor.match_name.as_str() != "CROSSPHERE_Bokeh" {
        return false;
    }
    let verified = || -> Option<bool> {
        let mut h = blake3::Hasher::new();
        h.update_reader(std::fs::File::open(path).ok()?).ok()?;
        Some(h.finalize().to_hex().as_str() == BUILD)
    };
    let ok = std::env::var_os("BAE_DISABLE_CUDA_BOKEH").is_none()
        && !module.caps().output_is_watermarked
        && module.params().iter().map(|p| p.disk_id.0).eq(IDS)
        && verified() == Some(true);
    if trace() {
        bae_aex_runner::eprintln!("BAE CUDA Bokeh: verified and enabled={ok}");
    }
    ok
}

#[derive(Debug)]
struct Aperture {
    radius: f64,
    blades: i32,
    angle: f64,
    gain: f32,
    threshold: f32,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Span {
    first: i32,
    last: i32,
    dy: i32,
    weight: f32,
}

impl Aperture {
    fn from_values(v: &[ParamValue], scale: f64) -> Option<Self> {
        use ParamValue as V;
        if v.len() != IDS.len() || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let number = |index: usize, default: f64| match v[index] {
            V::None => Some(default),
            V::Float(x) if x.is_finite() => Some(x),
            _ => None,
        };
        let no_layer = |index: usize| matches!(v[index], V::None | V::Layer(0));
        let radius = number(0, 20.0)? * scale;
        let blades = match v[1] {
            V::None => 6,
            V::Int(n) => n,
            _ => return None,
        };
        let exposure = number(8, 10.0)?;
        let angle = number(5, 90.0)?;
        if !(0.25..=48.0).contains(&radius)
            || !(3..=10).contains(&blades)
            || angle.abs() > 360000.0
            || !(0.0..=16.0).contains(&exposure)
            || !no_layer(6)
            || !no_layer(12)
            || !matches!(v[10], V::None | V::Bool(true))
            || !matches!(v[17], V::None | V::Bool(false))
            || !matches!(v[22], V::None | V::Bool(false))
            || !matches!(v[23], V::None | V::Choice(1))
            || !matches!(v[24], V::None | V::Float(0.0) | V::Int(0))
        {
            return None;
        }
        for i in [2, 3, 4, 9, 16, 20, 21] {
            if number(i, 0.0)?.abs() > 1e-7 {
                return None;
            }
        }
        Some(Self {
            radius,
            blades,
            angle,
            gain: (exposure * 0.6) as f32,
            threshold: 0.1,
        })
    }
    fn spans(&self) -> Vec<Span> {
        use std::f64::consts::PI;
        let extent = (self.radius + 0.5).ceil() as i32;
        let step = PI / f64::from(self.blades);
        let edge = self.radius * step.cos();
        let normals: Vec<_> = (0..self.blades)
            .map(|i| (self.angle.to_radians() + step * (2 * i + 1) as f64).sin_cos())
            .collect();
        let mut runs: Vec<Span> = Vec::new();
        for y in -extent..=extent {
            for x in -extent..=extent {
                let mut count = 0;
                for j in 0..8 {
                    let sy = y as f64 + (j as f64 - 3.5) / 8.0;
                    for k in 0..8 {
                        let sx = x as f64 + (k as f64 - 3.5) / 8.0;
                        if normals
                            .iter()
                            .all(|&(sin, cos)| sx * cos + sy * sin <= edge)
                        {
                            count += 1;
                        }
                    }
                }
                if count == 0 {
                    continue;
                }
                // Convolution reverses the offsets (important for odd blades).
                let weight = count as f32 / 64.0;
                if let Some(last) = runs.last_mut()
                    && last.dy == -y
                    && last.first == 1 - x
                    && last.weight == weight
                {
                    last.first -= 1
                } else {
                    runs.push(Span {
                        first: -x,
                        last: -x,
                        dy: -y,
                        weight,
                    });
                }
            }
        }
        runs
    }
}
thread_local! {
    static WORKER: RefCell<Option<Result<driver::Gpu,String>>> = const {RefCell::new(None)};
}

// A viewer may request only a rectangle within a larger input. Its
// aperture must still sample the entire source, including beyond the ROI.
fn inside(input: u32, origin: i32, extent: u32) -> bool {
    extent > 0
        && origin >= 0
        && (origin as u32)
            .checked_add(extent)
            .is_some_and(|end| end <= input)
}

pub(super) fn render(
    when: &When,
    values: &[ParamValue],
    src: &World<'_>,
    dst: &mut World<'_>,
    context: &FrameContext,
    other: bool,
) -> bool {
    let began = Instant::now();
    if trace() {
        bae_aex_runner::eprintln!(
            "BAE CUDA Bokeh: request {}x{} -> {}x{} @ {:?}, layer {:?}",
            src.width,
            src.height,
            dst.width,
            dst.height,
            dst.origin,
            when.layer.bounds
        );
    }
    let reason = if other
        || !context.same.is_empty()
        || !context.masks.is_empty()
        || when.layer.adjustment
        || (when.layer.pixel_aspect - 1.0).abs() > 1e-6
    {
        "layer or mask dependency"
    } else if src.depth != dst.depth
        || !matches!(src.depth, Depth::Eight | Depth::Sixteen)
        || src.width == 0
        || src.height == 0
        || src.width > 16384
        || src.height > 16384
        || src.width as u64 * src.height as u64 > 48_000_000
        || !inside(src.width, dst.origin[0], dst.width)
        || !inside(src.height, dst.origin[1], dst.height)
        || src.origin != [0, 0]
        || ((when.layer.bounds[2] - when.layer.bounds[0]) * when.scale - f64::from(src.width)).abs()
            > 1.0
        || ((when.layer.bounds[3] - when.layer.bounds[1]) * when.scale - f64::from(src.height))
            .abs()
            > 1.0
    {
        "unsupported size, depth or crop"
    } else if let Some(params) = Aperture::from_values(values, when.scale) {
        let taps = params.spans();
        let result = WORKER.with(|w| {
            let mut worker = w.borrow_mut();
            let gpu = worker.get_or_insert_with(driver::Gpu::open);
            match gpu {
                Ok(g) => g
                    .draw(src, dst, &params, &taps, when.linear)
                    .map(|success| (success, g.ordinal)),
                Err(why) => Err(why.clone()),
            }
        });
        match result {
            Ok((true, ordinal)) => {
                if trace() {
                    bae_aex_runner::eprintln!(
                        "BAE CUDA Bokeh: used device={ordinal} {}x{} {:?} scale={} linear={} radius={:.4} spans={} total_ms={:.3}",
                        src.width,
                        src.height,
                        src.depth,
                        when.scale,
                        when.linear,
                        params.radius,
                        taps.len(),
                        began.elapsed().as_secs_f64() * 1000.0
                    );
                }
                return true;
            }
            Ok((false, _)) => "alpha or out-of-range color",
            Err(why) => {
                if trace() {
                    bae_aex_runner::eprintln!("BAE CUDA Bokeh: {why}");
                }
                "CUDA unavailable"
            }
        }
    } else {
        "unsupported parameters"
    };
    if trace() {
        bae_aex_runner::eprintln!(
            "BAE CUDA Bokeh: original ({reason}) {}x{} {:?} origin={:?} scale={} layer={:?} controls={values:?}",
            src.width,
            src.height,
            src.depth,
            src.origin,
            when.scale,
            when.layer.bounds
        );
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unknown_and_auxiliary_parameters() {
        let mut v = vec![ParamValue::None; 27];
        assert_eq!(Aperture::from_values(&v, 0.125).unwrap().radius, 2.5);
        assert!(Aperture::from_values(&v[..26], 1.0).is_none());
        for (key, value) in [
            (6, ParamValue::Layer(55)),
            (12, ParamValue::Layer(2)),
            (0, ParamValue::Float(64.0)),
            (2, ParamValue::Float(0.25)),
            (9, ParamValue::Float(0.4)),
            (10, ParamValue::Bool(false)),
            (17, ParamValue::Bool(true)),
            (23, ParamValue::Choice(2)),
        ] {
            v[key] = value;
            assert!(Aperture::from_values(&v, 1.0).is_none());
            v[key] = ParamValue::None;
        }
    }
    #[test]
    fn viewport_bounds_are_checked() {
        assert!(inside(5472, 128, 5100));
        assert!(inside(1920, 0, 1920));
        assert!(!inside(1920, -1, 10));
        assert!(!inside(1920, 1919, 2));
        assert!(!inside(1920, 2, u32::MAX));
        assert!(!inside(1920, 0, 0));
    }
    #[test]
    fn coverage_has_expected_hexagon_area() {
        let v = vec![ParamValue::None; 27];
        let spans = Aperture::from_values(&v, 1.0).unwrap().spans();
        let area: f32 = spans
            .iter()
            .map(|s| (s.last - s.first + 1) as f32 * s.weight)
            .sum();
        assert!((area - 1039.23).abs() < 3.0);
        assert!(
            spans
                .iter()
                .all(|s| s.first <= s.last && s.last - s.first < 127)
        );
    }
}

#[cfg(test)]
mod gpu_tests {
    use super::*;
    #[test]
    #[ignore = "requires a visible SM 120 device"]
    fn native_aperture_crops_match_and_transparency_declines() {
        let gpu = driver::Gpu::open().unwrap();
        let mut controls = vec![ParamValue::None; 27];
        controls[0] = ParamValue::Float(15.25);
        let model = Aperture::from_values(&controls, 1.0).unwrap();
        let spans = model.spans();
        for depth in [Depth::Eight, Depth::Sixteen] {
            let (width, height) = (303, 115);
            let mut pixels = vec![0; depth.world_bytes(width, height)];
            let mut all = vec![0; pixels.len()];
            let mut crop = vec![0; depth.world_bytes(157, 81)];
            let bytes = depth.pixel_bytes();
            let row = depth.row_bytes(width);
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let offset = y * row + x * bytes;
                    let rgb = ((x * 13 + y * 11) % 255) as u8;
                    if depth == Depth::Eight {
                        pixels[offset..offset + 4].copy_from_slice(&[255, rgb, 47, 211]);
                    } else {
                        pixels[offset..offset + 8].copy_from_slice(&[
                            0,
                            128,
                            0,
                            rgb / 2,
                            0,
                            61,
                            0,
                            33,
                        ]);
                    }
                }
            }
            let src = World {
                width,
                height,
                origin: [0, 0],
                depth,
                pixels: &mut pixels,
            };
            let mut full = World {
                width,
                height,
                origin: [0, 0],
                depth,
                pixels: &mut all,
            };
            let mut region = World {
                width: 157,
                height: 81,
                origin: [127, 25],
                depth,
                pixels: &mut crop,
            };
            assert!(gpu.draw(&src, &mut full, &model, &spans, false).unwrap());
            assert!(gpu.draw(&src, &mut region, &model, &spans, false).unwrap());
            for y in 0..81 {
                let start = y * depth.row_bytes(157);
                let expected = (25 + y) * row + 127 * bytes;
                assert_eq!(
                    &region.pixels[start..start + 157 * bytes],
                    &full.pixels[expected..expected + 157 * bytes]
                );
            }
            assert_ne!(&src.pixels[..bytes], &full.pixels[..bytes]);
            src.pixels[..bytes].fill(0);
            region.pixels.fill(13);
            assert!(!gpu.draw(&src, &mut region, &model, &spans, false).unwrap());
            assert!(region.pixels.iter().all(|x| *x == 13));
        }
    }
}
