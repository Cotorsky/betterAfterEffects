mod pressure;
use after_effects_sys as ae;
use libloading::os::windows::Library;
use std::{
    ffi::{OsString, c_void},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::OnceLock,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
type Entry = unsafe extern "C" fn(
    i32,
    *mut ae::PF_InData,
    *mut ae::PF_OutData,
    ae::PF_ParamList,
    *mut ae::PF_LayerDef,
    *mut c_void,
) -> i32;
struct Backend {
    _vendor: Library,
    run: Entry,
    tag: u32,
}
fn load() -> Option<Backend> {
    let mut h = std::ptr::null_mut();
    let mut buf = [0u16; 32768];
    // SAFETY: look up our own module. AE holds its lifetime across this invocation.
    let len = unsafe {
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            mainB as *const () as *const u16,
            &mut h,
        ) == 0
        {
            return None;
        }
        GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32) as usize
    };
    if len == 0 || len >= buf.len() {
        return None;
    }
    let mut os = OsString::from_wide(&buf[..len]);
    let me = PathBuf::from(&os);
    let name = me.file_name()?.to_str()?;
    os.push(".vendor");
    let vendor = PathBuf::from(os);
    if !vendor.is_absolute() || vendor.is_symlink() {
        return None;
    }
    let item = include!(concat!(env!("OUT_DIR"), "/pins.rs"))
        .iter()
        .find(|(n, _, _)| n.eq_ignore_ascii_case(name))?;
    let hash = item.1;
    let mut digest = blake3::Hasher::new();
    digest
        .update_reader(std::fs::File::open(&vendor).ok()?)
        .ok()?;
    if digest.finalize().to_hex().as_str() != hash {
        return None;
    }
    // SAFETY: the build step verified the x64 registration and pinned the complete file.
    unsafe {
        let lib = Library::load_with_flags(vendor, 0x1100).ok()?;
        let run = *lib.get::<Entry>(b"mainB\0").ok()?;
        Some(Backend {
            _vendor: lib,
            run,
            tag: item.2,
        })
    }
}
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
type Handle = *mut c_void;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(sa: *mut c_void, owned: i32, name: *const u16) -> Handle;
    fn WaitForSingleObject(m: Handle, wait: u32) -> u32;
    fn ReleaseMutex(m: Handle) -> i32;
    fn CloseHandle(h: Handle) -> i32;
}
fn trace(t: std::fmt::Arguments<'_>) {
    static OUT: OnceLock<Option<PathBuf>> = OnceLock::new();
    if let Some(p) = OUT.get_or_init(|| std::env::var_os("BAE_RV_LOG").map(PathBuf::from))
        && p.is_absolute()
        && p.extension().is_some_and(|x| x == "log")
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
    {
        let _ = f.write_all(format!("{t}\n").as_bytes());
    }
}
struct Lock(Handle);
impl Lock {
    fn get(warm: &AtomicBool, cold: bool) -> Option<Self> {
        let name: Vec<u16> = format!("Local\\BAE_RenderInit_{}", std::process::id())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // The mutex belongs to this process' render modules. It is reentrant on this thread.
        unsafe {
            let h = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
            if h.is_null() {
                return None;
            }
            // A first call can recursively initialize other effects. Workers
            // waiting for the same effect leave the gate as soon as it is ready.
            let started = Instant::now();
            let limit = if cold { 120_000 } else { 800 };
            loop {
                match WaitForSingleObject(h, 25) {
                    0 | 128 => return Some(Self(h)),
                    258 if !(cold && warm.load(Ordering::Acquire))
                        && started.elapsed().as_millis() < limit =>
                    {
                        continue;
                    }
                    _ => {
                        CloseHandle(h);
                        return None;
                    }
                }
            }
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}
/// # Safety
/// Called by a compatible AE x64 host. The entry only schedules vendor work.
/// All pixel buffers and data handles keep their original host lifetime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mainB(
    cmd: i32,
    i: *mut ae::PF_InData,
    o: *mut ae::PF_OutData,
    p: ae::PF_ParamList,
    out: *mut ae::PF_LayerDef,
    extra: *mut c_void,
) -> i32 {
    static BE: OnceLock<Option<Backend>> = OnceLock::new();
    static PRE: AtomicBool = AtomicBool::new(false);
    static RENDER: AtomicBool = AtomicBool::new(false);
    let Some(b) = BE.get_or_init(load).as_ref() else {
        return ae::PF_Err_BAD_CALLBACK_PARAM;
    };
    let original = || unsafe { (b.run)(cmd, i, o, p, out, extra) };
    let state = match cmd {
        ae::PF_Cmd_SMART_PRE_RENDER => &PRE,
        ae::PF_Cmd_SMART_RENDER | ae::PF_Cmd_RENDER => &RENDER,
        ae::PF_Cmd_GLOBAL_SETDOWN => {
            pressure::release();
            PRE.store(false, Ordering::Release);
            RENDER.store(false, Ordering::Release);
            return original();
        }
        _ => return original(),
    };
    let first = !state.load(Ordering::Acquire);
    if !first && (cmd == ae::PF_Cmd_SMART_PRE_RENDER || !pressure::tight(b.tag)) {
        return original();
    }
    let start = Instant::now();
    let lock = Lock::get(state, first);
    if first
        && state.load(Ordering::Acquire)
        && (cmd == ae::PF_Cmd_SMART_PRE_RENDER || !pressure::tight(b.tag))
    {
        drop(lock);
        return original();
    }
    let wait = start.elapsed().as_millis();
    if first && lock.is_none() && !state.load(Ordering::Acquire) {
        trace(format_args!(
            "{} timeout waiting for safe initialization",
            b.tag
        ));
        return ae::PF_Interrupt_CANCEL;
    }
    trace(format_args!(
        "{} begin {} wait_ms={} guard={}",
        b.tag,
        cmd,
        wait,
        lock.is_some()
    ));
    let rc = original();
    if rc == 0 {
        state.store(true, Ordering::Release);
    }
    trace(format_args!(
        "{} end {} elapsed_ms={} rc={}",
        b.tag,
        cmd,
        start.elapsed().as_millis(),
        rc
    ));
    rc
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn another_ready_worker_does_not_queue_behind_first_frame() {
        let ready = AtomicBool::new(false);
        let held = Lock::get(&ready, true).unwrap();
        std::thread::scope(|s| {
            let job = s.spawn(|| Lock::get(&ready, true).is_none());
            ready.store(true, Ordering::Release);
            assert!(job.join().unwrap());
        });
        drop(held);
    }
    #[test]
    fn nested_checkout_on_the_owner_is_reentrant() {
        let ready = AtomicBool::new(false);
        let _outer = Lock::get(&ready, true).unwrap();
        let _inner = Lock::get(&ready, true).unwrap();
    }
}
