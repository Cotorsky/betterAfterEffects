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
}
fn load() -> Option<Backend> {
    let mut h = std::ptr::null_mut();
    let mut buf = [0u16; 32768];
    // SAFETY: look up our own module. AE holds its lifetime across this invocation.
    let len = unsafe {
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            EntryPointFunc as *const () as *const u16,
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
    let hash = include!(concat!(env!("OUT_DIR"), "/pins.rs"))
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))?
        .1;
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
        let run = *lib.get::<Entry>(b"EntryPointFunc\0").ok()?;
        Some(Backend { _vendor: lib, run })
    }
}
fn empty_teardown(cmd: i32, empty: bool) -> bool {
    cmd == ae::PF_Cmd_SEQUENCE_SETDOWN && empty
}
/// # Safety
/// Called only by an AE-compatible x64 host with the live pointers for cmd.
/// The adapter does not own the effect's sequence handles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EntryPointFunc(
    cmd: i32,
    i: *mut ae::PF_InData,
    o: *mut ae::PF_OutData,
    p: ae::PF_ParamList,
    out: *mut ae::PF_LayerDef,
    extra: *mut c_void,
) -> i32 {
    static BE: OnceLock<Option<Backend>> = OnceLock::new();
    let Some(b) = BE.get_or_init(load).as_ref() else {
        return ae::PF_Err_BAD_CALLBACK_PARAM;
    };
    // During preset application AE may reset an empty sequence on a worker and
    // subsequently ask to dispose it. No vendor storage exists for that request.
    if cmd == ae::PF_Cmd_SEQUENCE_SETDOWN
        && !i.is_null()
        && empty_teardown(cmd, unsafe { (*i).sequence_data.is_null() })
    {
        if !o.is_null() {
            unsafe { (*o).sequence_data = std::ptr::null_mut() }
        }
        return 0;
    }
    // SAFETY: forward every other request, including authorization, UI, render
    // and disposal of all allocated handles, without altering any parameters.
    unsafe { (b.run)(cmd, i, o, p, out, extra) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_skip_absent_storage() {
        for k in 0..ae::PF_Cmd_NUM_CMDS {
            assert!(!empty_teardown(k, false));
            assert_eq!(empty_teardown(k, true), k == ae::PF_Cmd_SEQUENCE_SETDOWN);
        }
    }
}
