//! Resource policy for the CUDA adapters. Never change the host's MFR flags.
//! Hysteresis affects scratch retention and concurrency, not pixel math.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static DEVICE_LOW: AtomicBool = AtomicBool::new(false);
static HOST_LOW: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Default)]
struct Status {
    size: u32,
    load: u32,
    physical: u64,
    available: u64,
    commit_limit: u64,
    commit_left: u64,
    address_space: u64,
    address_left: u64,
    extended: u64,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(out: *mut Status) -> i32;
}

fn tight(left: u64, low: u64, was_low: bool) -> bool {
    left < low + if was_low { low / 8 } else { 0 }
}

pub fn host_low() -> bool {
    let mut status = Status {
        size: size_of::<Status>() as u32,
        ..Status::default()
    };
    // SAFETY: the complete MEMORYSTATUSEX is writable for the call.
    let known = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    let low = !known
        || tight(
            status.available.min(status.commit_left),
            (status.physical / 8).clamp(2 << 30, 24 << 30),
            HOST_LOW.load(Relaxed),
        )
        || std::env::var_os("BAE_TEST_LOW_RAM").is_some();
    HOST_LOW.store(low, Relaxed);
    low
}

pub fn device_low() -> bool {
    DEVICE_LOW.load(Relaxed) || std::env::var_os("BAE_TEST_LOW_VRAM").is_some()
}

pub fn observe(free: usize, total: usize) -> bool {
    let low = tight(
        free as u64,
        (total as u64 / 4).clamp(2 << 30, 8 << 30),
        DEVICE_LOW.load(Relaxed),
    );
    DEVICE_LOW.store(low, Relaxed);
    device_low()
}

// Keep a separate hard floor even for the last in-flight request.
pub fn fits(bytes: usize, free: usize, total: usize) -> bool {
    let reserve = (total / 8).clamp(1536 << 20, 4 << 30);
    bytes <= free.saturating_sub(reserve)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_and_recovery() {
        assert_eq!(size_of::<Status>(), 64);
        assert!(tight(7 << 30, 8 << 30, false));
        assert!(tight(8 << 30, 8 << 30, true));
        assert!(!tight(9 << 30, 8 << 30, true));
        assert!(!fits(1 << 30, (5 << 30) - 1, 32 << 30));
        assert!(fits(1 << 30, 5 << 30, 32 << 30));
        assert!(!fits(1, 0, 32 << 30));
    }
}
