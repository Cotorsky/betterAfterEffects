use super::{BAD, Res, Settings, ae};
use std::ptr;
type Color = [f32; 4];
const TINY: f32 = 1e-7;
#[derive(Copy, Clone)]
struct Frame {
    ptr: *mut u8,
    stride: usize,
    depth: i16,
    w: i32,
    h: i32,
    ox: i32,
    oy: i32,
}
impl Frame {
    fn wrap(v: &ae::PF_LayerDef, depth: i16) -> Res<Self> {
        let size = match depth {
            8 => 4,
            16 => 8,
            32 => 16,
            _ => return Err(BAD),
        };
        if v.data.is_null()
            || v.width < 1
            || v.height < 1
            || v.width > 1000000
            || v.height > 1000000
            || v.rowbytes < v.width * size
        {
            return Err(BAD);
        }
        Ok(Self {
            ptr: v.data.cast(),
            stride: v.rowbytes as usize,
            depth,
            w: v.width,
            h: v.height,
            ox: v.origin_x,
            oy: v.origin_y,
        })
    }
    #[inline]
    fn addr(self, x: i32, y: i32) -> *mut u8 {
        debug_assert!(x >= 0 && y >= 0 && x < self.w && y < self.h);
        self.ptr
            .wrapping_add(y as usize * self.stride + x as usize * (self.depth as usize / 2))
    }
    // The host owns ARGB rows for the duration of the synchronous render only.
    #[inline]
    fn read(self, x: i32, y: i32) -> Color {
        if x < 0 || x >= self.w || y < 0 || y >= self.h {
            return [0.; 4];
        }
        let addr = self.addr(x, y);
        unsafe {
            match self.depth {
                8 => ptr::read_unaligned(addr.cast::<[u8; 4]>()).map(|x| x as f32 / 255.),
                16 => ptr::read_unaligned(addr.cast::<[u16; 4]>()).map(|x| x as f32 / 32768.),
                _ => ptr::read_unaligned(addr.cast::<Color>()),
            }
        }
    }
    #[inline]
    fn write(self, x: i32, y: i32, p: Color) {
        if x < 0 || x >= self.w || y < 0 || y >= self.h {
            return;
        }
        let addr = self.addr(x, y);
        unsafe {
            match self.depth {
                8 => {
                    ptr::write_unaligned(addr.cast::<[u8; 4]>(), p.map(|v| (v * 255. + 0.5) as u8))
                }
                16 => ptr::write_unaligned(
                    addr.cast::<[u16; 4]>(),
                    p.map(|v| ((v * 32768. + 0.5) as u16).min(32768)),
                ),
                _ => ptr::write_unaligned(addr.cast::<Color>(), p),
            }
        }
    }
    fn move_pixels(self, to: Self) {
        let dx = to.ox - self.ox;
        let dy = to.oy - self.oy;
        for y in 0..to.h {
            if dx >= 0 && dx + to.w <= self.w && y + dy >= 0 && y + dy < self.h {
                unsafe {
                    ptr::copy(
                        self.addr(dx, y + dy),
                        to.addr(0, y),
                        to.w as usize * self.depth as usize / 2,
                    )
                }
            } else {
                for x in 0..to.w {
                    to.write(x, y, self.read(x + dx, y + dy))
                }
            }
        }
    }
    fn centroid(self) -> Option<(f32, f32)> {
        let mut ax = 0.;
        let mut ay = 0.;
        let mut sum = 0.;
        let step = (self.w.max(self.h) / 512).max(1) as usize;
        for y in (0..self.h).step_by(step) {
            for x in (0..self.w).step_by(step) {
                let a = self.read(x, y)[0] as f64;
                ax += a * (x as f64 + 0.5);
                ay += a * (y as f64 + 0.5);
                sum += a;
            }
        }
        (sum > 0.).then_some((
            self.ox as f32 + (ax / sum) as f32,
            self.oy as f32 + (ay / sum) as f32,
        ))
    }
}
fn combine(p: Color, q: Color, f: f32) -> Color {
    if p[0] <= TINY || q[0] <= TINY {
        return p;
    }
    let mut out = p;
    for j in 1..4 {
        out[j] += f * (q[j] * (p[0] / q[0]) - p[j]);
    }
    out
}
fn rnd(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    n as f32 / 4294967296. - 0.5
}
fn mosaic(src: Frame, x: i32, y: i32, bx: f32, by: f32, j: f32) -> Color {
    let nx = (x as f32 / bx).floor();
    let ny = (y as f32 / by).floor();
    let k = (nx as u32).wrapping_mul(196613) ^ (ny as u32).wrapping_mul(4256249);
    let cx = bx * (nx + 0.5 + rnd(k ^ 0x34567812) * j);
    let cy = by * (ny + 0.5 + rnd(k ^ 0x64371ab5) * j);
    let mut sum = [0.; 4];
    for oy in [-0.25, 0.25] {
        for ox in [-0.25, 0.25] {
            let xx = ((cx + bx * ox) as i32).clamp(0, src.w - 1);
            let yy = ((cy + by * oy) as i32).clamp(0, src.h - 1);
            let s = src.read(xx, yy);
            for i in 0..4 {
                sum[i] += s[i] * 0.25
            }
        }
    }
    sum
}
// A rolling box filter. Memory is proportional to width and independent of layer height.
fn smooth(
    src: Frame,
    rx: i32,
    ry: i32,
    dark: bool,
    mut output: impl FnMut(i32, i32, Color),
) -> Res<()> {
    let mut cols = Vec::<[f64; 4]>::new();
    cols.try_reserve_exact(src.w as usize)
        .map_err(|_| ae::PF_Err_OUT_OF_MEMORY)?;
    cols.resize(src.w as usize, [0.; 4]);
    let column = |cols: &mut [[f64; 4]], y: i32, k: f64| {
        if y >= 0 && y < src.h {
            for (x, a) in cols.iter_mut().enumerate() {
                let p = src.read(x as i32, y);
                a[0] += k * p[0] as f64;
                if dark {
                    a[1] += k * p[1].min(p[2]).min(p[3]).max(0.) as f64
                } else {
                    for c in 1..4 {
                        a[c] += k * p[c] as f64
                    }
                }
            }
        }
    };
    for y in 0..ry.min(src.h) {
        column(&mut cols, y, 1.)
    }
    for y in 0..src.h {
        column(&mut cols, y + ry, 1.);
        column(&mut cols, y - ry - 1, -1.);
        let mut s = [0f64; 4];
        for a in cols.iter().take(rx as usize) {
            for c in 0..4 {
                s[c] += a[c]
            }
        }
        for x in 0..src.w {
            if x + rx < src.w {
                let a = cols[(x + rx) as usize];
                for c in 0..4 {
                    s[c] += a[c]
                }
            }
            if x > rx {
                let a = cols[(x - rx - 1) as usize];
                for c in 0..4 {
                    s[c] -= a[c]
                }
            }
            output(x, y, s.map(|v| v as f32));
        }
    }
    Ok(())
}
fn dehaze(src: Frame, dst: Frame, p: &Settings) -> Res<()> {
    let amount = p.v[2].clamp(-100., 100.) * 0.01;
    let offset = p.v[3].clamp(-50., 50.) * 0.01;
    let r = (src.w.min(src.h) / 48).clamp(2, 90);
    if amount == 0. && offset == 0. {
        return Ok(());
    }
    smooth(src, r, r, true, |x, y, sum| {
        let mut s = src.read(x, y);
        if s[0] <= TINY || sum[0] <= TINY {
            return;
        }
        let a = s[0];
        let low = (sum[1] / sum[0]).clamp(0., 1.);
        let lum = (0.2126 * s[1] + 0.7152 * s[2] + 0.0722 * s[3]) / a;
        let veil = (0.23 + 0.69 * low - 0.18 * lum.clamp(0., 1.)).clamp(0.06, 0.78);
        let power = amount * veil;
        let trans = if power >= 0. {
            1. / (1. - power)
        } else {
            1. + power
        };
        for c in &mut s[1..] {
            let q = *c / a;
            let v = (q - 0.88) * trans + 0.88 + offset;
            *c = a * if src.depth == 32 { v } else { v.clamp(0., 1.) };
        }
        dst.write(x + src.ox - dst.ox, y + src.oy - dst.oy, s);
    })
}
fn protect(src: Frame, dst: Frame, p: &Settings, track: Option<Frame>) -> Res<()> {
    let v = &p.v;
    let (xx, yy) = track.and_then(Frame::centroid).unwrap_or((v[10], v[24]));
    let cx = xx - src.ox as f32;
    let cy = yy - src.oy as f32;
    let ax = (v[2] * v[5] * p.sx).max(0.1);
    let ay = (v[2] * v[6] * p.sy).max(0.1);
    let (sin, cos) = v[7].to_radians().sin_cos();
    let bx = (v[21] * p.sx).max(1.);
    let by = (v[21] * p.sy).max(1.);
    let j = v[22] * 0.01;
    let feather = v[3].clamp(0.01, 1.);
    let blur = v[16] < 1.5;
    let shade = |x: i32, y: i32, q: Color| {
        let u = x as f32 + 0.5 - cx;
        let t = y as f32 + 0.5 - cy;
        let a = (u * cos + t * sin) / ax;
        let b = (t * cos - u * sin) / ay;
        let m = a * a + b * b;
        if m >= 1. {
            return;
        }
        let f = ((1. - m.sqrt()) / feather).clamp(0., 1.);
        let weight = f * f * (3. - 2. * f);
        let s = src.read(x, y);
        let sample = if blur {
            q
        } else {
            mosaic(src, x, y, bx, by, j)
        };
        dst.write(
            x + src.ox - dst.ox,
            y + src.oy - dst.oy,
            combine(s, sample, weight),
        );
    };
    if blur {
        let rx = (v[18] * p.sx).round().clamp(0., src.w as f32) as i32;
        let ry = (v[18] * p.sy).round().clamp(0., src.h as f32) as i32;
        if rx > 0 || ry > 0 {
            smooth(src, rx, ry, false, shade)?
        }
    } else {
        let dx = ax * cos.abs() + ay * sin.abs() + 1.;
        let dy = ay * cos.abs() + ax * sin.abs() + 1.;
        for y in ((cy - dy) as i32).max(0)..((cy + dy) as i32).min(src.h) {
            for x in ((cx - dx) as i32).max(0)..((cx + dx) as i32).min(src.w) {
                shade(x, y, [0.; 4])
            }
        }
    }
    Ok(())
}
pub(super) fn draw(
    p: &Settings,
    a: &ae::PF_LayerDef,
    b: &mut ae::PF_LayerDef,
    track: Option<&ae::PF_LayerDef>,
    bits: i16,
) -> Res<()> {
    if b.width <= 0 || b.height <= 0 {
        return Ok(());
    }
    let src = Frame::wrap(a, bits)?;
    let dst = Frame::wrap(b, bits)?;
    src.move_pixels(dst);
    if p.w {
        protect(src, dst, p, track.and_then(|q| Frame::wrap(q, bits).ok()))
    } else {
        dehaze(src, dst, p)
    }
}
