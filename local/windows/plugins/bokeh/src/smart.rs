//! SmartFX negotiation. The stock effect retains every parameter and owns
//! the original sequence state. The adapter uses a separate layer checkout.
use super::{BAD, Call, ae, kernel, note};
use std::{
    cell::Cell,
    collections::HashMap,
    ffi::c_void,
    ptr::null_mut,
    sync::{Arc, LazyLock, Mutex},
    time::Instant,
};
const LAYER: i32 = 27301;
struct Plan {
    original: usize,
    delete: ae::PF_DeletePreRenderDataFunc,
    lens: kernel::Aperture,
    width: i32,
    height: i32,
    bits: i16,
}
static PLANS: LazyLock<Mutex<HashMap<usize, Arc<Plan>>>> = LazyLock::new(Default::default);
unsafe extern "C" fn release(ptr: *mut c_void) {
    let item = PLANS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&(ptr as usize));
    if let Some(p) = item
        && let Some(f) = p.delete
    {
        // SAFETY: the original callback owns its original, unchanged pointer.
        unsafe { f(p.original as *mut c_void) }
    }
}

#[derive(Clone, Copy)]
struct Observation {
    native: ae::PF_PreRenderCallbacks,
    primary: bool,
    extra: bool,
}
thread_local! {static OBS:Cell<Option<Observation>>=const{Cell::new(None)};}
// Observe public layer requests made during this synchronous pre-render only.
// Any non-primary input is a reason to keep the original algorithm.
unsafe extern "C" fn observe(
    r: ae::PF_ProgPtr,
    index: i32,
    id: i32,
    req: *const ae::PF_RenderRequest,
    time: i32,
    step: i32,
    scale: u32,
    result: *mut ae::PF_CheckoutResult,
) -> i32 {
    let Some(mut o) = OBS.get() else { return BAD };
    let Some(f) = o.native.checkout_layer else {
        return BAD;
    };
    if index == 0 && !o.primary && id != LAYER {
        o.primary = true;
    } else {
        o.extra = true;
    }
    OBS.set(Some(o));
    // SAFETY: exact argument forwarding to the pre-render checkout callback.
    unsafe { f(r, index, id, req, time, step, scale, result) }
}

fn scalar(d: &ae::PF_InData, i: i32) -> Option<f64> {
    let checkout = d.inter.checkout_param?;
    let checkin = d.inter.checkin_param?;
    // SAFETY: checkout fills a host parameter at the requested time. Read only
    // the union field selected by its type, and release even unknown types.
    unsafe {
        let mut p: ae::PF_ParamDef = std::mem::zeroed();
        if checkout(
            d.effect_ref,
            i,
            d.current_time,
            d.time_step,
            d.time_scale,
            &mut p,
        ) != 0
        {
            return None;
        }
        let x = match p.param_type {
            ae::PF_Param_FIX_SLIDER => Some(p.u.fd.value as f64 / 65536.),
            ae::PF_Param_SLIDER => Some(p.u.sd.value as f64),
            ae::PF_Param_ANGLE => Some(p.u.ad.value as f64 / 65536.),
            ae::PF_Param_CHECKBOX => Some(p.u.bd.value as f64),
            ae::PF_Param_POPUP => Some(p.u.pd.value as f64),
            _ => None,
        };
        if checkin(d.effect_ref, &mut p) != 0 || x.is_none() {
            note(format_args!(
                "unknown-parameter\tindex={i}\ttype={}",
                p.param_type
            ));
            return None;
        }
        x
    }
}

fn bae_has_aux(d: &ae::PF_InData, index: i32) -> bool {
    // BAE can populate deferred layer inputs after its initial size query.
    // Its checkout_param returns an empty world only for an unassigned layer.
    let (Some(get), Some(put)) = (d.inter.checkout_param, d.inter.checkin_param) else {
        return true;
    };
    // SAFETY: same live effect_ref and current time, always release the value.
    unsafe {
        let mut p: ae::PF_ParamDef = std::mem::zeroed();
        if get(
            d.effect_ref,
            index,
            d.current_time,
            d.time_step,
            d.time_scale,
            &mut p,
        ) != 0
        {
            return true;
        }
        let active = p.param_type != ae::PF_Param_LAYER
            || !p.u.ld.data.is_null()
            || p.u.ld.width > 0
            || p.u.ld.height > 0;
        put(d.effect_ref, &mut p) != 0 || active
    }
}
static BAE: LazyLock<bool> = LazyLock::new(|| {
    std::env::current_exe().is_ok_and(|p| {
        p.file_name()
            .is_some_and(|v| v.eq_ignore_ascii_case("bae-aex-runner.exe"))
    })
});
fn aperture(d: &ae::PF_InData, s: f64) -> Option<kernel::Aperture> {
    for (i, normal) in [
        (3, 0.),
        (4, 0.),
        (5, 0.),
        (10, 0.),
        (11, 1.),
        (17, 0.),
        (18, 0.),
        (21, 0.),
        (22, 0.),
        (23, 0.),
        (24, 1.),
        (25, 0.),
    ] {
        let x = scalar(d, i)?;
        if (x - normal).abs() > 0.00001 {
            note(format_args!("original\tcontrol={i}\tvalue={x}"));
            return None;
        }
    }
    kernel::Aperture::new(
        scalar(d, 1)? * s,
        scalar(d, 2)? as i32,
        scalar(d, 6)?,
        scalar(d, 9)?,
    )
}

// The stock and CUDA frames differ. Tell SmartFX even for a bounds query,
// so the host does not recycle images cached by a different implementation.
pub(super) fn mix_mode(c: Call, ready: bool) -> bool {
    // SAFETY: called on SMART_PRE_RENDER with live non-null input and extra.
    let (d, ex) = unsafe { (&*c.ind, &*c.extra.cast::<ae::PF_PreRenderExtra>()) };
    let Some(cb) = (unsafe { ex.cb.as_ref() }) else {
        return false;
    };
    let Some(mix) = cb.GuidMixInPtr else {
        return false;
    };
    let mut mode = *b"CotorskyBokeh/v1.0.0/Ar00";
    let n = mode.len();
    mode[n - 2] = u8::from(ready);
    mode[n - 1] = match std::env::var("BAE_CUDA_BOKEH_CURVE").as_deref() {
        Ok("srgb") => 1,
        Err(_) | Ok("gamma24") => 0,
        _ => 2,
    };
    if std::env::var("CUDA_VISIBLE_DEVICES").is_ok_and(|x| x == "-1" || x.is_empty()) {
        mode[n - 2] = 2;
    }
    // SAFETY: the host reads these immutable bytes synchronously.
    let code = unsafe { mix(d.effect_ref, n as u32, mode.as_ptr().cast()) };
    if code != 0 {
        note(format_args!("original\tcache key rejected={code}"));
    }
    code == 0
}
pub(super) fn pre(c: Call) -> i32 {
    // SAFETY: these are only dereferenced on the SDK's SMART_PRE_RENDER
    // selector. The callback table and pre-render output belong to this call.
    let (d, mut ex) = unsafe { (&*c.ind, *(c.extra as *const ae::PF_PreRenderExtra)) };
    if ex.input.is_null() || ex.output.is_null() || ex.cb.is_null() {
        return c.stock();
    }
    // SAFETY: non-null input and callbacks are valid for this command.
    let (input, original) = unsafe { (*ex.input, *ex.cb) };
    let Some(checkout) = original.checkout_layer else {
        return c.stock();
    };
    let (sx, sy) = (d.downsample_x, d.downsample_y);
    // A depth of zero is used by AE for bounds queries without pixels.
    if input.bitdepth == 0 {
        return c.stock();
    }
    if !matches!(input.bitdepth, 8 | 16)
        || sx.den == 0
        || sy.den == 0
        || sx.num <= 0
        || sy.num <= 0
        || d.width <= 0
        || d.height <= 0
        || d.pixel_aspect_ratio.num as u32 != d.pixel_aspect_ratio.den
    {
        note(format_args!(
            "original\tgeometry\tdepth={}\t{}x{}",
            input.bitdepth, d.width, d.height
        ));
        return c.stock();
    }
    let scale = sx.num as f64 / sx.den as f64;
    if (scale - sy.num as f64 / sy.den as f64).abs() > 1e-7 {
        return c.stock();
    }
    let width = (d.width as f64 * scale).ceil() as i32;
    let height = (d.height as f64 * scale).ceil() as i32;
    if !fits(width, height) {
        return c.stock();
    }
    let mut callbacks = original;
    callbacks.checkout_layer = Some(observe);
    ex.cb = &mut callbacks;
    let prev = OBS.replace(Some(Observation {
        native: original,
        primary: false,
        extra: false,
    }));
    let result = Call {
        extra: std::ptr::from_mut(&mut ex).cast(),
        ..c
    }
    .stock();
    let obs = OBS.replace(prev);
    if result != 0 {
        return result;
    }
    if !matches!(
        obs,
        Some(Observation {
            primary: true,
            extra: false,
            ..
        })
    ) {
        note("original\tadditional-layer-or-time");
        return result;
    }
    let Some(lens) = aperture(d, scale) else {
        return result;
    };
    // Do not infer the layer popups from the native checkout list alone.
    // Some hosts defer their native requests until the smart render.
    for index in [7, 13] {
        let mut probe = input.output_request;
        probe.rect = ae::PF_LRect {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        };
        // SAFETY: both indices are layer parameters in the pinned build.
        let mut r: ae::PF_CheckoutResult = unsafe { std::mem::zeroed() };
        let code = unsafe {
            checkout(
                d.effect_ref,
                index,
                LAYER + index,
                &probe,
                d.current_time,
                d.time_step,
                d.time_scale,
                &mut r,
            )
        };
        let bounds = r.max_result_rect;
        if code != 0
            || r.ref_width != 0
            || r.ref_height != 0
            || bounds.right > bounds.left
            || bounds.bottom > bounds.top
        {
            note(format_args!(
                "original\tauxiliary={index}\tcode={code}\tref={}x{}\tmax={}x{}",
                r.ref_width, r.ref_height, bounds.right, bounds.bottom
            ));
            return result;
        }
    }
    // Request a separate complete source. It is checked in independently.
    // The stock checkout remains available for all runtime fallbacks.
    let mut req = input.output_request;
    req.rect = ae::PF_LRect {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    // SAFETY: zero-initialized result and request live for the synchronous call.
    let status = unsafe {
        let mut res: ae::PF_CheckoutResult = std::mem::zeroed();
        checkout(
            d.effect_ref,
            0,
            LAYER,
            &req,
            d.current_time,
            d.time_step,
            d.time_scale,
            &mut res,
        )
    };
    if status != 0 {
        note(format_args!("original\tcheckout={status}"));
        return result;
    }
    // SAFETY: native pre-render completed successfully; preserve its data
    // and destructor, and pass them back unchanged on native fallback.
    let output = unsafe { &mut *ex.output };
    let p = Arc::new(Plan {
        original: output.pre_render_data as usize,
        delete: output.delete_pre_render_data_func,
        lens,
        width,
        height,
        bits: input.bitdepth,
    });
    let key = Arc::as_ptr(&p) as usize;
    let mut plans = PLANS.lock().unwrap_or_else(|e| e.into_inner());
    plans.insert(key, p);
    output.pre_render_data = key as *mut c_void;
    output.delete_pre_render_data_func = Some(release);
    result
}

fn fits(w: i32, h: i32) -> bool {
    (1..=16384).contains(&w)
        && (1..=16384).contains(&h)
        && i64::from(w) * i64::from(h) <= 48_000_000
}
fn plane(world: &ae::PF_LayerDef, bits: i16) -> bool {
    let bytes = if bits == 8 { 4 } else { 8 };
    !world.data.is_null()
        && fits(world.width, world.height)
        && world.rowbytes >= world.width * bytes
        && world.rowbytes <= (1 << 24)
        && ((world.world_flags & ae::PF_WorldFlag_DEEP) != 0) == (bits == 16)
}
fn buffer(len: usize) -> Option<Vec<u8>> {
    let mut b = Vec::new();
    b.try_reserve_exact(len).ok()?;
    b.resize(len, 0);
    Some(b)
}
struct Checked(ae::PF_ProgPtr, ae::PF_SmartRenderCallbacks);
impl Drop for Checked {
    fn drop(&mut self) {
        if let Some(checkin) = self.1.checkin_layer_pixels {
            // SAFETY: balances the private checkout exactly once.
            unsafe {
                checkin(self.0, LAYER);
            }
        }
    }
}
thread_local! {static OUTPUT:Cell<*mut ae::PF_EffectWorld>=const{Cell::new(null_mut())};}
unsafe extern "C" fn reuse_output(_: ae::PF_ProgPtr, dst: *mut *mut ae::PF_EffectWorld) -> i32 {
    if dst.is_null() || OUTPUT.get().is_null() {
        return BAD;
    }
    // SAFETY: same host-supplied output pointer, scoped to this fallback.
    unsafe {
        *dst = OUTPUT.get();
    }
    0
}
fn draw(
    c: Call,
    ex: &ae::PF_SmartRenderExtra,
    p: &Plan,
    acquired: &mut *mut ae::PF_EffectWorld,
) -> Result<(), String> {
    let began = Instant::now();
    // SAFETY: these pointers are live only for this smart render call.
    let (d, cb, request) = unsafe { (&*c.ind, *ex.cb, *ex.input) };
    if *BAE && (bae_has_aux(d, 7) || bae_has_aux(d, 13)) {
        return Err("assigned layer (BAE)".into());
    }
    if request.bitdepth != p.bits {
        return Err("depth change".into());
    }
    let take = cb.checkout_layer_pixels.ok_or("no input")?;
    let give = cb.checkout_output.ok_or("no output")?;
    let mut source = null_mut();
    // SAFETY: the unique checkout is registered in the matching pre-render.
    if unsafe { take(d.effect_ref, LAYER, &mut source) } != 0 {
        return Err("input checkout".into());
    }
    let guard = Checked(d.effect_ref, cb);
    // SAFETY: the checkout remains live while guard is held.
    let src = unsafe { source.as_ref() }.ok_or("empty layer")?;
    if !plane(src, p.bits)
        || src.width != p.width
        || src.height != p.height
        || src.origin_x != 0
        || src.origin_y != 0
    {
        return Err(format!(
            "partial input {}x{}@{},{} expected {}x{} bits={} flags={}",
            src.width,
            src.height,
            src.origin_x,
            src.origin_y,
            p.width,
            p.height,
            p.bits,
            src.world_flags
        ));
    }
    let (w, h) = (p.width as u32, p.height as u32);
    let bytes = if p.bits == 8 { 4 } else { 8 };
    let stride = kernel::stride(w, bytes);
    let mut a = buffer(stride * h as usize).ok_or("input memory")?;
    let mut b = buffer(a.len()).ok_or("output memory")?;
    for y in 0..h as usize {
        // SAFETY: checked row pitch, dimensions and destination buffer length.
        unsafe {
            std::ptr::copy_nonoverlapping(
                src.data.cast::<u8>().add(y * src.rowbytes as usize),
                a.as_mut_ptr().add(y * stride),
                w as usize * bytes,
            );
        }
    }
    drop(guard);
    // Render into private storage. No host output bytes are touched on errors.
    let device = kernel::draw(w, h, bytes, &mut a, &mut b, &p.lens, false)?;
    let mut output = null_mut();
    // SAFETY: the host supplies the output world for this call.
    if unsafe { give(d.effect_ref, &mut output) } != 0 {
        return Err("output checkout".into());
    }
    *acquired = output;
    // SAFETY: output is the host's returned, writable world.
    let dst = unsafe { output.as_mut() }.ok_or("empty output")?;
    let (x, y) = (dst.origin_x, dst.origin_y);
    if !plane(dst, p.bits) || x < 0 || y < 0 || x > p.width - dst.width || y > p.height - dst.height
    {
        return Err(format!(
            "partial output {}x{}@{},{}",
            dst.width, dst.height, x, y
        ));
    }
    for row in 0..dst.height as usize {
        let pos = (y as usize + row) * stride + x as usize * bytes;
        // SAFETY: output lies entirely within the validated full input plane.
        unsafe {
            std::ptr::copy_nonoverlapping(
                b.as_ptr().add(pos),
                dst.data.cast::<u8>().add(row * dst.rowbytes as usize),
                dst.width as usize * bytes,
            );
        }
    }
    note(format_args!(
        "cuda\tframe={}/{}\tdevice={device}\tinput={w}x{h}\toutput={}x{}@{x},{y}\tbpc={}\tms={:.2}",
        d.current_time,
        d.time_scale,
        dst.width,
        dst.height,
        p.bits,
        began.elapsed().as_secs_f64() * 1000.0
    ));
    Ok(())
}
pub(super) fn render(c: Call) -> i32 {
    // SAFETY: only called for SMART_RENDER. No caller data outlives the call.
    let mut ex = unsafe { *(c.extra as *const ae::PF_SmartRenderExtra) };
    if ex.input.is_null() || ex.cb.is_null() {
        return c.stock();
    }
    // SAFETY: the host provides a valid SmartRenderInput.
    let mut input = unsafe { *ex.input };
    let plan = PLANS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(input.pre_render_data as usize))
        .cloned();
    let Some(p) = plan else {
        note("original\tnative smart render");
        return c.stock();
    };
    let mut acquired = null_mut();
    match draw(c, &ex, &p, &mut acquired) {
        Ok(()) => return 0,
        Err(reason) => note(format_args!("original\t{reason}")),
    }
    // The SDK permits a single output checkout. If we already acquired the
    // world before rejecting its layout, reuse that exact unmodified world.
    let mut callbacks = unsafe { *ex.cb };
    let previous = OUTPUT.replace(acquired);
    if !acquired.is_null() {
        callbacks.checkout_output = Some(reuse_output);
        ex.cb = &mut callbacks;
    }
    input.pre_render_data = p.original as *mut c_void;
    ex.input = &mut input;
    let status = Call {
        extra: std::ptr::from_mut(&mut ex).cast(),
        ..c
    }
    .stock();
    OUTPUT.set(previous);
    status
}
