//! Minimal Windows CUDA driver interface. No driver or runtime is loaded for
//! other effects. Two render slots hold private contexts on a matching GPU.
use super::World;
use super::{Aperture, Span};
use libloading::os::windows::Library;
use std::ffi::{c_int, c_uint, c_void};
use std::ptr::{from_mut, null_mut};

type Ptr = *mut c_void;
type DevicePtr = u64;
type Status = c_int;
type Result<T> = std::result::Result<T, String>;

macro_rules! driver {
    ($($name:ident : $symbol:literal ($($param:ty),*)),* $(,)?) => {
        struct Api {
            $($name: unsafe extern "system" fn($($param),*) -> Status,)*
            _dll: Library,
        }
        impl Api {
            fn load() -> Result<Self> {
                // SAFETY: restrict loading to the system driver. The signatures
                // below are the named 64-bit CUDA Driver API functions. The DLL
                // is held until the context and all allocations are gone.
                unsafe {
                    let dll=Library::load_with_flags("nvcuda.dll", 0x800).map_err(|e|e.to_string())?;
                    Ok(Self { $($name:*dll.get(concat!($symbol,"\0").as_bytes()).map_err(|e|e.to_string())?,)*
                     _dll:dll })
                }
            }
        }
    }
}

driver! {
    init:"cuInit"(c_uint),
    count:"cuDeviceGetCount"(*mut c_int),
    device:"cuDeviceGet"(*mut c_int,c_int),
    attr:"cuDeviceGetAttribute"(*mut c_int,c_int,c_int),
    create:"cuCtxCreate_v2"(*mut Ptr,c_uint,c_int),
    destroy:"cuCtxDestroy_v2"(Ptr),
    push:"cuCtxPushCurrent_v2"(Ptr),
    pop:"cuCtxPopCurrent_v2"(*mut Ptr),
    load_module:"cuModuleLoadData"(*mut Ptr,*const c_void),
    function:"cuModuleGetFunction"(*mut Ptr,Ptr,*const std::ffi::c_char),
    memory:"cuMemGetInfo_v2"(*mut usize,*mut usize),
    alloc:"cuMemAlloc_v2"(*mut DevicePtr,usize),
    free:"cuMemFree_v2"(DevicePtr),
    upload:"cuMemcpyHtoD_v2"(DevicePtr,*const c_void,usize),
    download:"cuMemcpyDtoH_v2"(*mut c_void,DevicePtr,usize),
    launch:"cuLaunchKernel"(Ptr,c_uint,c_uint,c_uint,c_uint,c_uint,c_uint,c_uint,Ptr,*mut Ptr,*mut Ptr),
}

fn ok(code: Status, op: &str) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("CUDA {op} error {code}"))
    }
}

pub(crate) struct Gpu {
    api: Api,
    ctx: Ptr,
    prefix: Ptr,
    aperture: Ptr,
    pub(super) ordinal: i32,
}
// SAFETY: a context is popped before it leaves open() and after each draw.
// The slot mutex gives one thread at a time exclusive use of this context.
// The driver module stays loaded for the entire lifetime of the context.
unsafe impl Send for Gpu {}
impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: all draws have completed and the context is detached.
        unsafe {
            (self.api.destroy)(self.ctx);
        }
    }
}
struct Current<'a>(&'a Api);
impl Drop for Current<'_> {
    fn drop(&mut self) {
        let mut previous = null_mut();
        // SAFETY: balances this thread's successful create or push.
        unsafe {
            (self.0.pop)(&mut previous);
        }
    }
}
struct Allocation<'a>(&'a Api, DevicePtr);
impl Drop for Allocation<'_> {
    fn drop(&mut self) {
        // SAFETY: allocation is released once before leaving its context.
        unsafe {
            (self.0.free)(self.1);
        }
    }
}

impl Gpu {
    pub(crate) fn open() -> Result<Self> {
        let api = Api::load()?;
        let mut n = 0;
        // SAFETY: all out parameters are live variables of the declared type.
        unsafe {
            ok((api.init)(0), "init")?;
            ok((api.count)(&mut n), "device count")?;
        }
        for ordinal in 0..n {
            let (mut device, mut major, mut minor) = (0, 0, 0);
            let mut ctx = null_mut();
            // SAFETY: device is from the enumerated set. Attributes 75/76
            // give the compute capability required by the embedded cubin.
            unsafe {
                ok((api.device)(&mut device, ordinal), "device")?;
                ok((api.attr)(&mut major, 75, device), "major")?;
                ok((api.attr)(&mut minor, 76, device), "minor")?;
                if (major, minor) != (12, 0) {
                    continue;
                }
                ok((api.create)(&mut ctx, 0, device), "context")?;
            }
            let mut gpu = Self {
                api,
                ctx,
                prefix: null_mut(),
                aperture: null_mut(),
                ordinal,
            };
            let mut module = null_mut();
            {
                let _current = Current(&gpu.api);
                let image = include_bytes!(env!("BAE_CUDA_KERNEL"));
                // SAFETY: image is our build-time cubin, function names
                // are static C strings. Module lifetime is the context's.
                unsafe {
                    ok(
                        (gpu.api.load_module)(&mut module, image.as_ptr().cast()),
                        "load",
                    )?;
                    ok(
                        (gpu.api.function)(&mut gpu.prefix, module, c"prefix".as_ptr()),
                        "prefix",
                    )?;
                    ok(
                        (gpu.api.function)(&mut gpu.aperture, module, c"aperture".as_ptr()),
                        "aperture",
                    )?;
                }
            }
            return Ok(gpu);
        }
        Err("no visible SM 120 device".into())
    }

    pub(crate) fn draw(
        &self,
        dst: &mut World<'_>,
        params: &Aperture,
        taps: &[Span],
        linear: bool,
    ) -> Result<bool> {
        let api = &self.api;
        let (mut w, mut h) = (dst.width, dst.height);
        let mut bits = dst.depth.pixel_bytes() as u32 * 2;
        let mut pitch = dst.depth.row_bytes(w) as u32;
        // The runner ABI provides only a linear flag. BAE's default
        // unmanaged projects use a pure 2.4 curve. Preserve the sRGB
        // alternative for projects with that working transfer.
        let mut linear = if linear {
            1_i32
        } else {
            match std::env::var("BAE_CUDA_BOKEH_CURVE").as_deref() {
                Ok("srgb") => 2,
                Err(_) | Ok("gamma24") => 0,
                _ => return Err("unsupported working transfer".into()),
            }
        };
        let mut gain = params.gain;
        let mut threshold = params.threshold;
        let pixels = pitch as usize * h as usize;
        let [mut x0, mut y0] = dst.origin;
        let (mut ow, mut oh) = (dst.width, dst.height);
        let mut out_pitch = dst.depth.row_bytes(ow) as u32;
        let out_len = out_pitch as usize * oh as usize;
        let prefix = w as usize * h as usize * 16;
        let spans = std::mem::size_of_val(taps);
        let required = pixels + prefix + spans + 4;
        if dst.pixels.len() != pixels || pixels != out_len || taps.is_empty() {
            return Err("invalid pixel layout".into());
        }
        // SAFETY: private context is live; the guard restores the previous
        // context even on allocation, dispatch or readback failure.
        unsafe {
            ok((api.push)(self.ctx), "push")?;
        }
        let _current = Current(api);
        let (mut avail, mut total, mut buffer) = (0, 0, 0);
        // SAFETY: sizes were bounded by the eligibility checks in bokeh.rs.
        unsafe {
            ok((api.memory)(&mut avail, &mut total), "memory")?;
            super::resources::observe(avail.saturating_sub(required), total);
            if required > total / 5 || !super::resources::fits(required, avail, total) {
                return Err("VRAM reserve".into());
            }
            ok((api.alloc)(&mut buffer, required), "allocate")?;
        }
        let _block = Allocation(api, buffer);
        let mut sums = buffer + pixels as u64;
        let mut table = sums + prefix as u64;
        let mut flag = table + spans as u64;
        let mut count = taps.len() as i32;
        let mut rejected = 0u32;
        macro_rules! args { ($($x:ident),*) => { [$(from_mut(&mut $x).cast::<c_void>()),*] } }
        let mut pass1 = args![
            buffer, sums, w, h, pitch, bits, linear, gain, threshold, flag
        ];
        let mut pass2 = args![
            sums, buffer, w, h, out_pitch, bits, linear, table, count, flag, x0, y0, ow, oh
        ];
        // SAFETY: all ranges are non-overlapping, aligned and sized above.
        // Kernel arguments are passed by address in the same order and size
        // as bokeh.cu. Synchronous downloads wait for both default-stream
        // launches. The upload finishes before readback into the same plane.
        unsafe {
            ok(
                (api.upload)(buffer, dst.pixels.as_ptr().cast(), pixels),
                "input",
            )?;
            ok((api.upload)(table, taps.as_ptr().cast(), spans), "spans")?;
            ok(
                (api.upload)(flag, from_mut(&mut rejected).cast(), 4),
                "reset flag",
            )?;
            ok(
                (api.launch)(
                    self.prefix,
                    w.div_ceil(128),
                    h,
                    1,
                    128,
                    1,
                    1,
                    0,
                    null_mut(),
                    pass1.as_mut_ptr(),
                    null_mut(),
                ),
                "prefix launch",
            )?;
            ok(
                (api.launch)(
                    self.aperture,
                    ow.div_ceil(32),
                    oh.div_ceil(8),
                    1,
                    32,
                    8,
                    1,
                    0,
                    null_mut(),
                    pass2.as_mut_ptr(),
                    null_mut(),
                ),
                "filter launch",
            )?;
            ok(
                (api.download)(from_mut(&mut rejected).cast(), flag, 4),
                "alpha",
            )?;
            if rejected != 0 {
                return Ok(false);
            }
            ok(
                (api.download)(dst.pixels.as_mut_ptr().cast(), buffer, out_len),
                "readback",
            )?;
        }
        Ok(true)
    }
}
