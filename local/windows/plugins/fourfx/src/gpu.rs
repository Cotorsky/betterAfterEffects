//! A single serialized CUDA stream per effect, using the device primary
//! context. Reuses a bounded scratch allocation and leaves the host's
//! previous context on top of the thread's context stack.
use super::{ae, controls::Plan, trace};
use libloading::os::windows::Library;
use std::{
    ffi::{c_char, c_void},
    ptr::{from_mut, null_mut},
    sync::Mutex,
};

type Ptr = *mut c_void;
type Result<T> = std::result::Result<T, String>;
macro_rules! driver{
 ($($field:ident : $symbol:literal ($($arg:ty),*)),* $(,)?)=>{
 struct Driver{$($field:unsafe extern "system" fn($($arg),*)->i32,)*_library:Library}
 impl Driver{
 fn open()->Result<Self>{
  // SAFETY: only the system driver. Function types follow the 64-bit CUDA ABI.
  unsafe{
   let lib=Library::load_with_flags("nvcuda.dll",0x800).map_err(|e|e.to_string())?;
   Ok(Self{$($field:*lib.get(concat!($symbol,"\0").as_bytes()).map_err(|e|e.to_string())?,)*_library:lib})
  }
 }
 }
 }
}
driver! {
 init:"cuInit"(u32),
 count:"cuDeviceGetCount"(*mut i32),
 get:"cuDeviceGet"(*mut i32,i32),
 attr:"cuDeviceGetAttribute"(*mut i32,i32,i32),
 retain:"cuDevicePrimaryCtxRetain"(*mut Ptr,i32),
 release:"cuDevicePrimaryCtxRelease_v2"(i32),
 push:"cuCtxPushCurrent_v2"(Ptr),
 pop:"cuCtxPopCurrent_v2"(*mut Ptr),
 load:"cuModuleLoadData"(*mut Ptr,*const c_void),
 unload:"cuModuleUnload"(Ptr),
 function:"cuModuleGetFunction"(*mut Ptr,Ptr,*const c_char),
 allocate:"cuMemAlloc_v2"(*mut u64,usize),
 free:"cuMemFree_v2"(u64),
 memory:"cuMemGetInfo_v2"(*mut usize,*mut usize),
 stream:"cuStreamCreate"(*mut Ptr,u32),
 destroy:"cuStreamDestroy_v2"(Ptr),
 sync:"cuStreamSynchronize"(Ptr),
 copy:"cuMemcpy2DAsync_v2"(*const Copy2D,Ptr),
 launch:"cuLaunchKernel"(Ptr,u32,u32,u32,u32,u32,u32,u32,Ptr,*mut Ptr,*mut Ptr),
}
fn check(code: i32, name: &str) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("CUDA {name} returned {code}"))
    }
}
#[repr(C)]
struct Copy2D {
    sx: usize,
    sy: usize,
    source: u32,
    from: Ptr,
    dev: u64,
    ar: Ptr,
    src_pitch: usize,
    dx: usize,
    dy: usize,
    dest: u32,
    to: Ptr,
    out: u64,
    other: Ptr,
    dst_pitch: usize,
    width: usize,
    height: usize,
}
struct Gpu {
    a: Driver,
    device: i32,
    ctx: Ptr,
    module: Ptr,
    stream: Ptr,
    kernel: Ptr,
    buf: u64,
    capacity: usize,
    field: Option<std::sync::Weak<[u64]>>,
}
// SAFETY: all calls are under GPU's mutex. The primary context is
// pushed onto the calling thread only for the duration of a dispatch.
unsafe impl Send for Gpu {}
struct Scope<'a>(&'a Driver, Ptr);
impl Drop for Scope<'_> {
    fn drop(&mut self) {
        let mut old = null_mut();
        // SAFETY: finish pending host accesses even after a failed launch.
        unsafe {
            if !self.1.is_null() {
                (self.0.sync)(self.1);
            }
            (self.0.pop)(&mut old);
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: release only resources owned by this module, not AE's context.
        unsafe {
            if (self.a.push)(self.ctx) == 0 {
                let _pop = Scope(&self.a, null_mut());
                if !self.stream.is_null() {
                    (self.a.sync)(self.stream);
                    (self.a.destroy)(self.stream);
                }
                if self.buf != 0 {
                    (self.a.free)(self.buf);
                }
                if !self.module.is_null() {
                    (self.a.unload)(self.module);
                }
            }
            (self.a.release)(self.device);
        }
    }
}
static GPU: Mutex<Option<Result<Gpu>>> = Mutex::new(None);
pub fn release() {
    if let Ok(mut g) = GPU.lock() {
        *g = None;
    }
}
impl Gpu {
    fn new() -> Result<Self> {
        let a = Driver::open()?;
        let mut n = 0;
        // SAFETY: checked status on each operation. Load our own embedded cubin.
        unsafe {
            check((a.init)(0), "init")?;
            check((a.count)(&mut n), "count")?;
            for ordinal in 0..n {
                let (mut d, mut major, mut minor) = (0, 0, 0);
                check((a.get)(&mut d, ordinal), "get")?;
                check((a.attr)(&mut major, 75, d), "major")?;
                check((a.attr)(&mut minor, 76, d), "minor")?;
                if (major, minor) != (12, 0) {
                    continue;
                }
                let mut ctx = null_mut();
                check((a.retain)(&mut ctx, d), "retain")?;
                let mut g = Gpu {
                    a,
                    device: d,
                    ctx,
                    module: null_mut(),
                    stream: null_mut(),
                    kernel: null_mut(),
                    buf: 0,
                    capacity: 0,
                    field: None,
                };
                {
                    check((g.a.push)(ctx), "push")?;
                    let _pop = Scope(&g.a, null_mut());
                    check((g.a.stream)(&mut g.stream, 1), "stream")?;
                    let bin = include_bytes!(env!("FOURFX_KERNEL"));
                    check((g.a.load)(&mut g.module, bin.as_ptr().cast()), "module")?;
                    check(
                        (g.a.function)(&mut g.kernel, g.module, c"process".as_ptr()),
                        "function",
                    )?;
                }
                trace(format_args!("device={ordinal} sm={major}.{minor}"));
                return Ok(g);
            }
        }
        Err("no compatible CUDA device".into())
    }
    fn draw(
        &mut self,
        a: &ae::PF_LayerDef,
        b: &ae::PF_LayerDef,
        bits: i32,
        plan: &Plan,
    ) -> Result<()> {
        let (mut w, mut h) = (a.width, a.height);
        let count = w as usize * h as usize;
        let tight = w as usize * bits as usize / 2;
        let size = (tight * h as usize).next_multiple_of(256);
        let bytes = size * 2 + count * plan.scratch;
        if bytes > (1024usize << 20) {
            return Err("allocation limit".into());
        }
        let api = &self.a;
        // SAFETY: the adapter validated world dimensions, depth and both pitches.
        // Copies respect the host's row padding; the two rectangles do not overlap.
        unsafe {
            check((api.push)(self.ctx), "push")?;
            let _guard = Scope(api, self.stream);
            let (mut free, mut total) = (0, 0);
            check((api.memory)(&mut free, &mut total), "memory")?;
            let grow = self.capacity < bytes;
            let low = super::resources::observe(
                free.saturating_sub(bytes.saturating_sub(self.capacity)),
                total,
            );
            if grow {
                self.field = None;
                if self.buf != 0 {
                    check((api.free)(self.buf), "free")?;
                    self.capacity = 0;
                    self.buf = 0;
                }
                check((api.memory)(&mut free, &mut total), "memory")?;
                if bytes > total / 8 || !super::resources::fits(bytes, free, total) {
                    return Err("VRAM reserve".into());
                }
                check((api.allocate)(&mut self.buf, bytes), "allocate")?;
                self.capacity = bytes;
            }
            let mut from = self.buf;
            let mut to = from + size as u64;
            let mut tmp = to + size as u64;
            let upload = Copy2D {
                sx: 0,
                sy: 0,
                source: 1,
                from: a.data.cast(),
                dev: 0,
                ar: null_mut(),
                src_pitch: a.rowbytes as usize,
                dx: 0,
                dy: 0,
                dest: 2,
                to: null_mut(),
                out: from,
                other: null_mut(),
                dst_pitch: tight,
                width: tight,
                height: h as usize,
            };
            let download = Copy2D {
                source: 2,
                from: null_mut(),
                dev: to,
                src_pitch: tight,
                dest: 1,
                to: b.data.cast(),
                out: 0,
                dst_pitch: b.rowbytes as usize,
                ..upload
            };
            check((api.copy)(&upload, self.stream), "upload")?;
            let (mut x, mut y, mut depth) = (b.origin_x, b.origin_y, bits);
            if let Some(field) = &plan.table {
                if field.len() != count || plan.scratch < 8 {
                    return Err("invalid mapping surface".into());
                }
                let key = std::sync::Arc::downgrade(field);
                if !self.field.as_ref().is_some_and(|held| held.ptr_eq(&key)) {
                    self.field = None;
                    let map = Copy2D {
                        from: field.as_ptr().cast_mut().cast(),
                        out: tmp,
                        src_pitch: w as usize * 8,
                        dst_pitch: w as usize * 8,
                        width: w as usize * 8,
                        ..upload
                    };
                    check((api.copy)(&map, self.stream), "map")?;
                    check((api.sync)(self.stream), "map sync")?;
                    self.field = Some(key);
                }
            } else {
                self.field = None;
            }
            let mut args = plan.args;
            for mut pass in 0..plan.passes {
                let mut p = [
                    from_mut(&mut from).cast::<c_void>(),
                    from_mut(&mut to).cast(),
                    from_mut(&mut tmp).cast(),
                    from_mut(&mut w).cast(),
                    from_mut(&mut h).cast(),
                    from_mut(&mut x).cast(),
                    from_mut(&mut y).cast(),
                    from_mut(&mut depth).cast(),
                    from_mut(&mut args).cast(),
                    from_mut(&mut pass).cast(),
                ];
                let (gx, gy) = if super::TAG == "sort" {
                    (h as u32, 1)
                } else {
                    ((w as u32).div_ceil(32), (h as u32).div_ceil(8))
                };
                check(
                    (api.launch)(
                        self.kernel,
                        gx,
                        gy,
                        1,
                        32,
                        8,
                        1,
                        0,
                        self.stream,
                        p.as_mut_ptr(),
                        null_mut(),
                    ),
                    "launch",
                )?;
            }
            check((api.sync)(self.stream), "kernel sync")?;
            check((api.copy)(&download, self.stream), "download")?;
            check((api.sync)(self.stream), "readback")?;
            // The stream has finished all host accesses. Release on pressure
            // even if the previous capacity happened to fit this frame.
            if low && (api.free)(self.buf) == 0 {
                trace(format_args!("trim scratch bytes={}", self.capacity));
                self.buf = 0;
                self.capacity = 0;
                self.field = None;
            }
        }
        Ok(())
    }
}
pub fn render(a: &ae::PF_LayerDef, b: &ae::PF_LayerDef, bits: i32, plan: &Plan) -> Result<()> {
    if !(1..=16384).contains(&a.width)
        || !(1..=16384).contains(&a.height)
        || i64::from(a.width) * i64::from(a.height) > 48_000_000
        || !matches!(bits, 8 | 16)
        || a.data.is_null()
        || b.data.is_null()
        || a.data == b.data
        || a.width != b.width
        || a.height != b.height
        || a.origin_x != b.origin_x
        || a.origin_y != b.origin_y
        || a.rowbytes < a.width * bits / 2
        || b.rowbytes < b.width * bits / 2
    {
        return Err("world layout".into());
    }
    let mut slot = GPU.lock().map_err(|_| "device lock")?;
    match slot.get_or_insert_with(Gpu::new) {
        Ok(g) => {
            let result = g.draw(a, b, bits, plan);
            if result.is_err() {
                // Drop owns synchronization and unwinds partially built state.
                *slot = None;
            }
            result
        }
        Err(e) => Err(e.clone()),
    }
}
