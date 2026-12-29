//! Local SmartFX adapter. One verified backend per binary. Initialization,
//! licensing, UI, persistence, layer requests and unsupported renders always
//! belong to the installed effect. Only selected image transforms are local.
#![deny(unsafe_op_in_unsafe_fn)]
use after_effects_sys as ae;
use libloading::os::windows::Library;
use std::{
    cell::Cell,
    ffi::{OsString, c_void},
    io::Write,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
mod controls;
use controls::Plan;
mod field;
mod gpu;
mod ramp_bounds;
#[path = "../../resources.rs"]
mod resources;
const TAG: &str = env!("FOURFX_TAG");
const BAD: i32 = ae::PF_Err_BAD_CALLBACK_PARAM;
type Entry = unsafe extern "C" fn(
    ae::PF_Cmd,
    *mut ae::PF_InData,
    *mut ae::PF_OutData,
    ae::PF_ParamList,
    *mut ae::PF_LayerDef,
    *mut c_void,
) -> ae::PF_Err;

pub(crate) fn trace(args: std::fmt::Arguments<'_>) {
    static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        std::env::var_os("FOURFX_TRACE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.extension().is_some_and(|e| e == "log"))
    });
    if let Some(file) = file
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(file)
    {
        let line = format!("{TAG} pid={} {args}\n", std::process::id());
        let _ = f.write_all(line.as_bytes());
    }
}
fn switched_off(value: &str, tag: &str) -> bool {
    value
        .split(',')
        .any(|t| matches!(t.trim(), "1" | "all") || t.trim() == tag)
}
fn disabled() -> bool {
    static DISABLED: OnceLock<bool> = OnceLock::new();
    *DISABLED.get_or_init(|| std::env::var("FOURFX_DISABLE").is_ok_and(|s| switched_off(&s, TAG)))
}
struct Backend {
    _lib: Library,
    run: Entry,
}
fn backend() -> Option<&'static Backend> {
    static BACKEND: OnceLock<Option<Backend>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut h = std::ptr::null_mut();
            let mut temp = [0u16; 32768];
            // SAFETY: the address and the module stay live for the whole host call.
            let len = unsafe {
                if GetModuleHandleExW(
                    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                        | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                    FourFxMain as *const () as *const u16,
                    &mut h,
                ) == 0
                {
                    return None;
                }
                GetModuleFileNameW(h, temp.as_mut_ptr(), temp.len() as u32) as usize
            };
            if len == 0 || len >= temp.len() {
                return None;
            }
            let mut os = OsString::from_wide(&temp[..len]);
            os.push(".vendor");
            let path = PathBuf::from(os);
            if !path.is_absolute() || path.is_symlink() {
                return None;
            }
            let mut b = blake3::Hasher::new();
            b.update_reader(std::fs::File::open(&path).ok()?).ok()?;
            if b.finalize().to_hex().as_str() != env!("FOURFX_ORIGINAL") {
                trace(format_args!("backend hash mismatch"));
                return None;
            }
            // SAFETY: host and back-end are Windows x64. The original effect is
            // identified by its entire file and validated effect registration.
            let lib = unsafe { Library::load_with_flags(&path, 0x1100) }.ok()?;
            let run = unsafe {
                *lib.get::<Entry>(concat!(env!("FOURFX_ENTRY"), "\0").as_bytes())
                    .ok()?
            };
            trace(format_args!("verified vendor, disabled={}", disabled()));
            Some(Backend { _lib: lib, run })
        })
        .as_ref()
}
static READY: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
struct Call {
    cmd: ae::PF_Cmd,
    i: *mut ae::PF_InData,
    o: *mut ae::PF_OutData,
    p: ae::PF_ParamList,
    out: *mut ae::PF_LayerDef,
    extra: *mut c_void,
    run: Entry,
}
impl Call {
    fn original(self) -> i32 {
        // SAFETY: the host owns these pointers for this synchronous call.
        unsafe { (self.run)(self.cmd, self.i, self.o, self.p, self.out, self.extra) }
    }
}
// Once checked out, a SmartFX pixel buffer may not be requested from
// the host twice. Hand the *same* checkout to the vendor on a miss.
// Each call is scoped to this thread, even when another layer nests.
#[derive(Clone, Copy)]
struct Lease {
    effect: ae::PF_ProgPtr,
    src: *mut ae::PF_LayerDef,
    dst: *mut ae::PF_LayerDef,
    cb: *const ae::PF_SmartRenderCallbacks,
}
thread_local! {static LEASE:Cell<Option<Lease>>=const {Cell::new(None)};}
unsafe extern "C" fn source(
    effect: ae::PF_ProgPtr,
    id: i32,
    world: *mut *mut ae::PF_LayerDef,
) -> i32 {
    let Some(l) = LEASE.get().filter(|l| l.effect == effect) else {
        return BAD;
    };
    if world.is_null() {
        return BAD;
    }
    // SAFETY: this scoped lease was checked out by the current effect.
    unsafe {
        if id == 0 {
            *world = l.src;
            0
        } else if let Some(f) = (*l.cb).checkout_layer_pixels {
            f(effect, id, world)
        } else {
            BAD
        }
    }
}
unsafe extern "C" fn dest(effect: ae::PF_ProgPtr, world: *mut *mut ae::PF_LayerDef) -> i32 {
    let Some(l) = LEASE.get().filter(|l| l.effect == effect) else {
        return BAD;
    };
    if world.is_null() {
        return BAD;
    }
    // SAFETY: as for source(), including the caller's out pointer.
    unsafe {
        if !l.dst.is_null() {
            *world = l.dst;
            0
        } else if let Some(f) = (*l.cb).checkout_output {
            f(effect, world)
        } else {
            BAD
        }
    }
}
impl Call {
    fn with_lease(mut self, l: Lease) -> i32 {
        // SAFETY: both callback tables live until the vendor returns. It is
        // given the real checkin callback and any auxiliary checkouts.
        let mut cb = unsafe { *l.cb };
        cb.checkout_layer_pixels = Some(source);
        cb.checkout_output = Some(dest);
        let mut extra = unsafe { *self.extra.cast::<ae::PF_SmartRenderExtra>() };
        extra.cb = &mut cb;
        self.extra = std::ptr::from_mut(&mut extra).cast();
        let old = LEASE.replace(Some(l));
        let err = self.original();
        LEASE.set(old);
        err
    }
    fn smart(self) -> i32 {
        let started = Instant::now();
        // SAFETY: called only for PF_Cmd_SMART_RENDER. The original pre-render
        // declared layer 0, checkout 0, on each supported configuration.
        let (Some(data), Some(extra)) = (unsafe { self.i.as_ref() }, unsafe {
            self.extra.cast::<ae::PF_SmartRenderExtra>().as_ref()
        }) else {
            return self.original();
        };
        let (Some(request), Some(cb)) = (unsafe { extra.input.as_ref() }, unsafe {
            extra.cb.as_ref()
        }) else {
            return self.original();
        };
        let (Some(get), Some(put)) = (cb.checkout_layer_pixels, cb.checkout_output) else {
            return self.original();
        };
        let bits = i32::from(request.bitdepth);
        let Some(mut plan) = controls::plan(data, bits) else {
            trace(format_args!("native controls bpc={bits}"));
            return self.original();
        };
        let effect = data.effect_ref;
        let mut src = std::ptr::null_mut();
        let mut dst = std::ptr::null_mut();
        // SAFETY: out pointers are writable, the host keeps both worlds live
        // for the duration of this call unless explicitly checked in.
        let err = unsafe { get(effect, 0, &mut src) };
        if err != 0 {
            return err;
        }
        if src.is_null() {
            return self.with_lease(Lease {
                effect,
                src,
                dst,
                cb,
            });
        }
        let err = unsafe { put(effect, &mut dst) };
        if err != 0 {
            return err;
        }
        let lease = Lease {
            effect,
            src,
            dst,
            cb,
        };
        if dst.is_null() || dst == src {
            return self.with_lease(lease);
        }
        let (a, b) = unsafe { (&*src, &*dst) };
        if (matches!(TAG, "efx" | "sort") || (TAG == "dir" && plan.passes == 3))
            && (a.origin_x != 0
                || a.origin_y != 0
                || a.width != data.width
                || a.height != data.height)
        {
            return self.with_lease(lease);
        }
        if TAG == "kira"
            && (a.width <= 0
                || a.height <= 0
                || a.width > a.height.saturating_mul(2)
                || a.height > a.width.saturating_mul(2))
        {
            trace(format_args!("native aspect"));
            return self.with_lease(lease);
        }
        if TAG == "dir" && plan.passes == 3 {
            if !(1..=16384).contains(&a.width) || !(1..=16384).contains(&a.height) {
                return self.with_lease(lease);
            }
            let (u, v) = (plan.args[0].abs(), plan.args[1].abs());
            let w = (u * a.width as f32 + v * a.height as f32).ceil() as usize + 4;
            let h = (v * a.width as f32 + u * a.height as f32).ceil() as usize + 4;
            let area = a.width as usize * a.height as usize;
            if w * h > 20_000_000 || w * h > 4 * area {
                return self.with_lease(lease);
            }
            plan.args[6] = w as f32;
            plan.args[7] = h as f32;
            plan.scratch = (32 * w * h).div_ceil(area);
        }
        if matches!(TAG, "g" | "db") && !field::prepare(self, lease, &mut plan, bits) {
            trace(format_args!("native geometry"));
            return self.with_lease(lease);
        }
        // A zero-strength noise/warp stack is an exact copy. This avoids
        // creating a device context when an animation is between bursts.
        if TAG == "g"
            && plan.args[0] == 2.
            && a.width > 0
            && a.height > 0
            && a.width == b.width
            && a.height == b.height
            && a.width <= 16384
            && a.height <= 16384
            && a.origin_x == b.origin_x
            && a.origin_y == b.origin_y
            && !a.data.is_null()
            && !b.data.is_null()
            && a.rowbytes >= a.width * bits / 2
            && b.rowbytes >= a.width * bits / 2
        {
            // SAFETY: the two checked-out CPU worlds have identical active geometry.
            unsafe {
                for y in 0..a.height as usize {
                    std::ptr::copy(
                        a.data.cast::<u8>().add(y * a.rowbytes as usize),
                        b.data.cast::<u8>().add(y * b.rowbytes as usize),
                        a.width as usize * bits as usize / 2,
                    );
                }
            }
            trace(format_args!("identity {}x{}", a.width, a.height));
            return cb
                .checkin_layer_pixels
                .map_or(0, |done| unsafe { done(effect, 0) });
        }
        let result = gpu::render(a, b, bits, &plan);
        match result {
            Ok(()) => {
                trace(format_args!(
                    "CUDA {}x{} @{},{} {}bpc time={}/{} ms={:.3}",
                    b.width,
                    b.height,
                    b.origin_x,
                    b.origin_y,
                    bits,
                    data.current_time,
                    data.time_scale,
                    started.elapsed().as_secs_f64() * 1e3
                ));
                if let Some(done) = cb.checkin_layer_pixels {
                    // SAFETY: the successful checkout is balanced here.
                    return unsafe { done(effect, 0) };
                }
                0
            }
            Err(e) => {
                trace(format_args!(
                    "native {e} {}x{} @{},{} -> {}x{} @{},{}",
                    a.width,
                    a.height,
                    a.origin_x,
                    a.origin_y,
                    b.width,
                    b.height,
                    b.origin_x,
                    b.origin_y
                ));
                self.with_lease(lease)
            }
        }
    }
    fn dispatch(self) -> i32 {
        if self.cmd == ae::PF_Cmd_SMART_RENDER && READY.load(Ordering::Acquire) && !disabled() {
            return self.smart();
        }
        if self.cmd == ae::PF_Cmd_SMART_PRE_RENDER && !self.i.is_null() && !self.extra.is_null() {
            // SAFETY: contribute to the host's dependency key without inspecting
            // the vendor's private pre-render data. Its own selector still runs.
            unsafe {
                let pre = &*self.extra.cast::<ae::PF_PreRenderExtra>();
                if let Some(mix) = pre.cb.as_ref().and_then(|c| c.GuidMixInPtr) {
                    let mut token = *env!("FOURFX_KEY")
                        .as_bytes()
                        .first_chunk::<64>()
                        .expect("build digest");
                    token[63] = u8::from(READY.load(Ordering::Acquire) && !disabled());
                    if std::env::var("CUDA_VISIBLE_DEVICES")
                        .is_ok_and(|v| v.is_empty() || v == "-1")
                    {
                        token[63] = 2;
                    }
                    let e = mix((*self.i).effect_ref, 64, token.as_ptr().cast());
                    if e != 0 {
                        READY.store(false, Ordering::Release);
                    }
                }
            }
        }
        let timing = self.cmd == ae::PF_Cmd_SMART_RENDER;
        let start = Instant::now();
        let err = self.original();
        if TAG == "yy"
            && self.cmd == ae::PF_Cmd_SMART_PRE_RENDER
            && err == 0
            && !self.i.is_null()
            && !self.extra.is_null()
        {
            // SAFETY: this selector supplies a live input and a writable
            // pre-render output. Leave the vendor data and callbacks intact.
            unsafe {
                let pre = &*self.extra.cast::<ae::PF_PreRenderExtra>();
                if let Some(out) = pre.output.as_mut() {
                    ramp_bounds::apply(&*self.i, out);
                }
            }
        }
        if timing {
            trace(format_args!(
                "original ms={:.3} result={err}",
                start.elapsed().as_secs_f64() * 1000.
            ));
        }
        if self.cmd == ae::PF_Cmd_GLOBAL_SETUP || self.cmd == ae::PF_Cmd_QUERY_DYNAMIC_FLAGS {
            // SAFETY: the host provided output is inspected only after a successful call.
            if err == 0 && !self.o.is_null() {
                let flags = unsafe { (*self.o).out_flags2 as u32 };
                if self.cmd == ae::PF_Cmd_GLOBAL_SETUP {
                    // SAFETY: the validated setup output belongs to this selector.
                    unsafe {
                        (*self.o).out_flags2 |= ae::PF_OutFlag2_I_MIX_GUID_DEPENDENCIES;
                    }
                    READY.store(
                        flags & ae::PF_OutFlag2_SUPPORTS_SMART_RENDER as u32 != 0
                            && flags & ae::PF_OutFlag2_OUTPUT_IS_WATERMARKED as u32 == 0,
                        Ordering::Release,
                    );
                } else if flags & ae::PF_OutFlag2_OUTPUT_IS_WATERMARKED as u32 != 0 {
                    READY.store(false, Ordering::Release);
                }
            }
        }
        if self.cmd == ae::PF_Cmd_GLOBAL_SETDOWN {
            READY.store(false, Ordering::Release);
            gpu::release();
            field::reset();
        }
        err
    }
}
/// Local effect entry point. All selectors use the caller's original ABI.
///
/// # Safety
/// The host provides valid command-specific pointers for the synchronous call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn FourFxMain(
    cmd: i32,
    i: *mut ae::PF_InData,
    o: *mut ae::PF_OutData,
    p: ae::PF_ParamList,
    out: *mut ae::PF_LayerDef,
    extra: *mut c_void,
) -> i32 {
    std::panic::catch_unwind(|| {
        let Some(b) = backend() else {
            return ae::PF_Err_INTERNAL_STRUCT_DAMAGED;
        };
        Call {
            cmd,
            i,
            o,
            p,
            out,
            extra,
            run: b.run,
        }
        .dispatch()
    })
    .unwrap_or(ae::PF_Err_INTERNAL_STRUCT_DAMAGED)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switch_is_per_effect_or_global() {
        assert!(!switched_off("dir,yy", "g"));
        assert!(switched_off("dir, g ", "g"));
        assert!(switched_off("all", "efx"));
        assert!(switched_off("1", "sort"));
        assert!(!switched_off("", "rgb"));
    }
    #[test]
    fn invalid_lease_never_uses_a_foreign_frame() {
        let effect = std::ptr::null_mut();
        let mut out = std::ptr::null_mut();
        // SAFETY: no host callback can run without a lease.
        assert_eq!(unsafe { source(effect, 0, &mut out) }, BAD);
        assert_eq!(unsafe { dest(effect, &mut out) }, BAD);
        assert!(out.is_null());
    }
}
