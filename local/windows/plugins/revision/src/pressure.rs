use libloading::os::windows::Library;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    sync::{Mutex, TryLockError},
    time::{Duration, Instant},
};
const GIB: u64 = 1 << 30;
#[repr(C)]
#[derive(Default)]
struct Ram {
    size: u32,
    load: u32,
    physical: u64,
    available: u64,
    commit_limit: u64,
    commit_left: u64,
    virtual_total: u64,
    virtual_left: u64,
    reserved: u64,
}
#[repr(C)]
#[derive(Default)]
struct Vram {
    total: u64,
    free: u64,
    used: u64,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(memory: *mut Ram) -> i32;
}
type Init = unsafe extern "C" fn() -> i32;
type Count = unsafe extern "C" fn(*mut u32) -> i32;
type Find = unsafe extern "C" fn(u32, *mut usize) -> i32;
type Get = unsafe extern "C" fn(usize, *mut Vram) -> i32;
struct Devices {
    _lib: Library,
    shutdown: Init,
    get: Get,
    devices: Vec<usize>,
}
impl Devices {
    fn open() -> Option<Self> {
        // Load the NVIDIA system driver only. A missing API never disables a vendor renderer.
        unsafe {
            let lib = Library::load_with_flags("nvml.dll", 0x800).ok()?;
            let init = *lib.get::<Init>(b"nvmlInit_v2\0").ok()?;
            let shutdown = *lib.get::<Init>(b"nvmlShutdown\0").ok()?;
            let count = *lib.get::<Count>(b"nvmlDeviceGetCount_v2\0").ok()?;
            let find = *lib.get::<Find>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
            let get = *lib.get::<Get>(b"nvmlDeviceGetMemoryInfo\0").ok()?;
            if init() != 0 {
                return None;
            }
            let mut d = Self {
                _lib: lib,
                shutdown,
                get,
                devices: vec![],
            };
            let mut n = 0;
            if count(&mut n) != 0 {
                return None;
            }
            for ix in 0..n.min(16) {
                let mut h = 0;
                if find(ix, &mut h) == 0 && h != 0 {
                    d.devices.push(h);
                }
            }
            Some(d)
        }
    }
    fn fraction(&self, was: bool) -> bool {
        self.devices.iter().any(|&dev| {
            let mut info = Vram::default();
            // Device handles stay valid between successful initialization and Drop.
            unsafe { (self.get)(dev, &mut info) == 0 && video_low(info.free, info.total, was) }
        })
    }
}
impl Drop for Devices {
    fn drop(&mut self) {
        // Balance only our own successful nvmlInit_v2 call.
        unsafe {
            (self.shutdown)();
        }
    }
}
fn video_low(free: u64, total: u64, was: bool) -> bool {
    let floor = (total / 5).clamp(1 << 30, 6 * GIB);
    total > 0 && free < floor + if was { floor / 5 } else { 0 }
}
fn host_low(was: bool) -> bool {
    let mut x = Ram {
        size: std::mem::size_of::<Ram>() as u32,
        ..Default::default()
    };
    // The zero-initialized buffer has the complete Windows MEMORYSTATUSEX ABI.
    if unsafe { GlobalMemoryStatusEx(&mut x) } == 0 {
        return true;
    }
    let floor = (x.physical / 8).clamp(4 * GIB, 24 * GIB);
    x.available.min(x.commit_left) < floor + if was { floor / 6 } else { 0 }
}
struct Meter {
    last: Instant,
    gpu: Option<Devices>,
    forced: bool,
}
static METER: Mutex<Option<Meter>> = Mutex::new(None);
static LOW: AtomicBool = AtomicBool::new(false);
pub fn tight(tag: u32) -> bool {
    let prior = LOW.load(Ordering::Acquire);
    let mut meter = match METER.try_lock() {
        Ok(x) => x,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => return prior,
    };
    if let Some(m) = &*meter
        && m.last.elapsed() < Duration::from_millis(350)
    {
        return prior;
    }
    let cold = meter.is_none();
    let m = meter.get_or_insert_with(|| Meter {
        last: Instant::now(),
        gpu: Devices::open(),
        forced: std::env::var_os("BAE_RV_TEST_PRESSURE").is_some(),
    });
    let limited = m.forced || host_low(prior) || m.gpu.as_ref().is_some_and(|d| d.fraction(prior));
    m.last = Instant::now();
    LOW.store(limited, Ordering::Release);
    if cold || prior != limited {
        super::trace(format_args!(
            "{} pressure={} cards={}",
            tag,
            limited,
            m.gpu.as_ref().map_or(0, |d| d.devices.len())
        ))
    }
    limited
}
pub fn release() {
    if let Ok(mut m) = METER.lock() {
        *m = None;
    }
    LOW.store(false, Ordering::Release)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds() {
        assert_eq!(std::mem::size_of::<Ram>(), 64);
        assert_eq!(std::mem::size_of::<Vram>(), 24);
        assert!(video_low(5 * GIB, 32 * GIB, false));
        assert!(!video_low(7 * GIB, 32 * GIB, false));
        assert!(video_low(7 * GIB, 32 * GIB, true));
        assert!(!video_low(8 * GIB, 32 * GIB, true));
        assert!(video_low(2 * GIB, 12 * GIB, false));
        assert!(!video_low(3 * GIB, 12 * GIB, true));
        assert!(!video_low(0, 0, false));
    }
}
