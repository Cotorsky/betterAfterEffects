//! Native SM 120 aperture kernel shared with our BAE implementation.
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
#[path = "driver.rs"]
mod driver;
#[path = "../../resources.rs"]
mod resources;

#[derive(Clone, Copy)]
struct Depth(usize);
impl Depth {
    fn pixel_bytes(self) -> usize {
        self.0
    }
    fn row_bytes(self, w: u32) -> usize {
        (w as usize * self.0).next_multiple_of(64)
    }
}
struct World<'a> {
    width: u32,
    height: u32,
    depth: Depth,
    origin: [i32; 2],
    pixels: &'a mut [u8],
}

#[derive(Debug)]
pub(crate) struct Aperture {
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

impl Aperture {
    pub(crate) fn new(radius: f64, blades: i32, angle: f64, exposure: f64) -> Option<Self> {
        if !(0.25..=48.0).contains(&radius)
            || !(3..=10).contains(&blades)
            || !(0.0..=16.).contains(&exposure)
            || !angle.is_finite()
            || angle.abs() > 360000.
        {
            return None;
        }
        Some(Self {
            radius,
            blades,
            angle,
            gain: (exposure * 0.6) as f32,
            threshold: 0.1,
        })
    }
}
// Avoid one persistent CUDA context per After Effects MFR thread.
type Slot = Mutex<Option<Result<driver::Gpu, String>>>;
static CUDA: [Slot; 2] = [const { Mutex::new(None) }; 2];
static NEXT: AtomicUsize = AtomicUsize::new(0);
pub(crate) fn reset() {
    for slot in &CUDA {
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
pub(crate) fn stride(w: u32, bytes: usize) -> usize {
    Depth(bytes).row_bytes(w)
}
/// All host callbacks must stay outside the slot. The staging plane is first
/// uploaded and only recycled for readback once CUDA has consumed the input.
pub(crate) fn draw(
    w: u32,
    h: u32,
    bytes: usize,
    lens: &Aperture,
    fill: impl FnOnce(&mut [u8]),
) -> Result<(i32, Vec<u8>, bool), String> {
    let tight = resources::host_low() || resources::device_low();
    let mut state = if tight {
        // Drain the second lane without blocking the first on an in-flight job.
        if let Ok(mut other) = CUDA[1].try_lock() {
            *other = None;
        }
        CUDA[0].lock().unwrap_or_else(|e| e.into_inner())
    } else {
        CUDA[0]
            .try_lock()
            .or_else(|_| CUDA[1].try_lock())
            .unwrap_or_else(|_| {
                CUDA[NEXT.fetch_add(1, Ordering::Relaxed) % 2]
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
            })
    };
    let gpu = state
        .get_or_insert_with(driver::Gpu::open)
        .as_ref()
        .map_err(Clone::clone)?;
    let len = stride(w, bytes) * h as usize;
    let mut plane = Vec::new();
    plane.try_reserve_exact(len).map_err(|_| "staging memory")?;
    plane.resize(len, 0);
    fill(&mut plane);
    let mut world = World {
        width: w,
        height: h,
        origin: [0, 0],
        depth: Depth(bytes),
        pixels: &mut plane,
    };
    if !gpu.draw(&mut world, lens, &lens.spans(), false)? {
        return Err("transparent pixels".into());
    }
    Ok((gpu.ordinal, plane, tight))
}
