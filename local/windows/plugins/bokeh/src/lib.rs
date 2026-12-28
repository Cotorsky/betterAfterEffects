mod kernel;
mod smart;

use after_effects_sys as ae;
use libloading::os::windows::Library;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

type Entry = unsafe extern "C" fn(
    ae::PF_Cmd,
    *mut ae::PF_InData,
    *mut ae::PF_OutData,
    ae::PF_ParamList,
    *mut ae::PF_LayerDef,
    *mut c_void,
) -> ae::PF_Err;

const ORIGINAL: &str = "fc975b0462db15729e04f2769a0f13743d695487ff23ddac8a4e3c435b94c688";
const BAD: i32 = ae::PF_Err_INTERNAL_STRUCT_DAMAGED;
static BACKEND: OnceLock<Result<(Library, Entry), String>> = OnceLock::new();
static READY: AtomicBool = AtomicBool::new(false);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut *mut c_void) -> i32;
    fn GetModuleFileNameW(module: *mut c_void, path: *mut u16, size: u32) -> u32;
}

fn own_folder() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut module = std::ptr::null_mut();
    let mut path = vec![0u16; 32768];
    // SAFETY: use our address to identify this DLL, without changing its ref count.
    let n = unsafe {
        if GetModuleHandleExW(6, CotorskyMain as *const () as *const u16, &mut module) == 0 {
            return None;
        }
        GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32)
    } as usize;
    if n == 0 || n >= path.len() {
        return None;
    }
    PathBuf::from(std::ffi::OsString::from_wide(&path[..n]))
        .parent()
        .map(|x| x.to_owned())
}
fn native() -> Result<(Library, Entry), String> {
    let here = own_folder().ok_or("no module location")?;
    let base = here
        .parent()
        .and_then(|p| p.parent())
        .ok_or("unexpected directory")?;
    let file = base.join("CotorskyBokehStore").join("Bokeh.native");
    note("library\tcompanion loading");
    let mut h = blake3::Hasher::new();
    h.update_reader(std::fs::File::open(&file).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if h.finalize().to_hex().as_str() != ORIGINAL {
        return Err("original version mismatch".into());
    }
    // SAFETY: load only the verified companion effect by absolute path.
    // Its public PiPL registers EntryPointFunc with the AE effect ABI.
    unsafe {
        let lib = Library::load_with_flags(file, 0x100 | 0x1000).map_err(|e| e.to_string())?;
        let entry = *lib
            .get::<Entry>(b"EntryPointFunc\0")
            .map_err(|e| e.to_string())?;
        Ok((lib, entry))
    }
}
fn note(msg: impl std::fmt::Display) {
    use std::io::Write;
    let Some(path) = std::env::var_os("COTORSKY_BOKEH_LOG") else {
        return;
    };
    let p = PathBuf::from(path);
    if !p.is_absolute() || p.extension().and_then(|s| s.to_str()) != Some("tsv") {
        return;
    }
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(p)
    {
        let line = format!("{}\t{}\n", std::process::id(), msg);
        let _ = out.write_all(line.as_bytes());
    }
}
#[derive(Clone, Copy)]
struct Call {
    entry: Entry,
    cmd: i32,
    ind: *mut ae::PF_InData,
    out: *mut ae::PF_OutData,
    params: ae::PF_ParamList,
    layer: *mut ae::PF_LayerDef,
    extra: *mut c_void,
}
impl Call {
    fn stock(self) -> i32 {
        // SAFETY: forwards the host-owned arguments synchronously and unmodified,
        // except for command-local SmartFX callbacks or data described in smart.rs.
        unsafe {
            (self.entry)(
                self.cmd,
                self.ind,
                self.out,
                self.params,
                self.layer,
                self.extra,
            )
        }
    }
    fn dispatch(self) -> i32 {
        if self.cmd == ae::PF_Cmd_GLOBAL_SETUP {
            let e = self.stock();
            // SAFETY: global setup writes the host's valid output structure.
            let flags = unsafe { self.out.as_ref() }
                .map(|o| o.out_flags2)
                .unwrap_or(-1);
            // Keep the mode in the cache key as well as in the PiPL.
            if e == 0
                && let Some(o) = unsafe { self.out.as_mut() }
            {
                o.out_flags2 |= ae::PF_OutFlag2_I_MIX_GUID_DEPENDENCIES;
            }
            let ready = e == 0
                && flags & ae::PF_OutFlag2_OUTPUT_IS_WATERMARKED == 0
                && std::env::var_os("BAE_DISABLE_CUDA_BOKEH").is_none()
                && std::env::var_os("COTORSKY_BOKEH_STOCK").is_none();
            READY.store(ready, Ordering::Release);
            note(format_args!(
                "setup\terr={e}\tready={ready}\tflags={flags:x}"
            ));
            return e;
        }
        if self.cmd == ae::PF_Cmd_GLOBAL_SETDOWN {
            READY.store(false, Ordering::Release);
            kernel::reset();
            return self.stock();
        }
        if !self.extra.is_null() && !self.ind.is_null() {
            if self.cmd == ae::PF_Cmd_SMART_PRE_RENDER {
                let ready = READY.load(Ordering::Acquire);
                if !smart::mix_mode(self, ready) || !ready {
                    return self.stock();
                }
                return smart::pre(self);
            }
            if self.cmd == ae::PF_Cmd_SMART_RENDER {
                return smart::render(self);
            }
        }
        if self.cmd == ae::PF_Cmd_RENDER {
            note("original\tclassic")
        }
        self.stock()
    }
}
/// Adobe effect entry point.
///
/// # Safety
/// The host supplies the live pointer set specified by the AE SDK for cmd.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn CotorskyMain(
    cmd: i32,
    ind: *mut ae::PF_InData,
    out: *mut ae::PF_OutData,
    params: ae::PF_ParamList,
    layer: *mut ae::PF_LayerDef,
    extra: *mut c_void,
) -> i32 {
    std::panic::catch_unwind(|| match BACKEND.get_or_init(native) {
        Ok((_, entry)) => {
            if std::env::var_os("COTORSKY_BOKEH_TRACE").is_some() {
                note(format_args!("cmd\t{}", cmd));
            }
            Call {
                entry: *entry,
                cmd,
                ind,
                out,
                params,
                layer,
                extra,
            }
            .dispatch()
        }
        Err(e) => {
            note(format_args!("load error\t{e}"));
            BAD
        }
    })
    .unwrap_or(BAD)
}
