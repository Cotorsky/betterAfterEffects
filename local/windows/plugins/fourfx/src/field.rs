//! Learn a stable, input-independent pixel mapping from an authorized
//! render of a coordinate surface. No user image is cached. Non-repeating
//! controls, fractional coverage and unsupported combinations stay native.
use super::{Call, Lease, Plan, ae, trace};
use std::sync::{Arc, Mutex};
type Key = ([u32; 16], [i32; 9]);
struct Last {
    key: Key,
    map: Option<Arc<[u64]>>,
}
static LAST: Mutex<Option<Last>> = Mutex::new(None);
// Don't make several render workers build the same field. In-flight
// jobs may proceed through their ordinary renderer without waiting.
static BUILDING: Mutex<()> = Mutex::new(());
pub(super) fn reset() {
    if let Ok(mut last) = LAST.lock() {
        *last = None;
    }
}
unsafe extern "C" fn local_checkin(_: ae::PF_ProgPtr, _: i32) -> i32 {
    0
}
fn opaque(src: &ae::PF_LayerDef) -> bool {
    for y in 0..src.height {
        // SAFETY: layout was checked by prepare; use only the active columns.
        let line = unsafe {
            std::slice::from_raw_parts(
                src.data
                    .cast::<u8>()
                    .add(y as usize * src.rowbytes as usize),
                8 * src.width as usize,
            )
        };
        if !line
            .as_chunks::<8>()
            .0
            .iter()
            .all(|b| b[0] == 0 && b[1] == 128)
        {
            return false;
        }
    }
    true
}
pub(super) fn prepare(call: Call, l: Lease, plan: &mut Plan, bits: i32) -> bool {
    if super::resources::host_low() {
        reset();
        // The coordinate renderer requires two full calibration surfaces
        // and a retained map. Keep ordinary non-calibrated effects eligible.
        if plan.args[0] >= 3. {
            trace(format_args!("RAM reserve: native geometry"));
            return false;
        }
    }
    if plan.args[0] < 3. {
        return true;
    }
    let diffusion = super::TAG == "db";
    // SAFETY: these are the original worlds for this SmartFX request.
    let (a, b, request, d) = unsafe {
        (
            &*l.src,
            &*l.dst,
            &*(*call.extra.cast::<ae::PF_SmartRenderExtra>()).input,
            &*call.i,
        )
    };
    let (w, h) = (a.width, a.height);
    if bits != 16
        || (!diffusion && !request.pre_render_data.is_null())
        || w != b.width
        || h != b.height
        || a.origin_x != b.origin_x
        || a.origin_y != b.origin_y
        || !(1..=8192).contains(&w)
        || !(1..=8192).contains(&h)
        || a.data.is_null()
        || b.data.is_null()
        || a.rowbytes < w * 8
        || b.rowbytes < w * 8
        || !(65536..=8_400_000).contains(&(w * h))
        || ((plan.args[0] == 3. || (plan.args[1] == 1. && plan.args[2] == 1.)) && !opaque(a))
    {
        return false;
    }
    let mut key = [0; 16];
    for (dst, src) in key.iter_mut().zip(plan.args) {
        *dst = src.to_bits();
    }
    let key = (
        key,
        [
            w,
            h,
            a.origin_x,
            a.origin_y,
            d.width,
            d.height,
            d.quality,
            d.appl_id,
            request.output_request.channel_mask,
        ],
    );
    {
        let Ok(mut last) = LAST.lock() else {
            return false;
        };
        if let Some(entry) = last.as_ref().filter(|e| e.key == key) {
            if let Some(field) = &entry.map {
                plan.table = Some(field.clone());
                return true;
            }
        } else {
            *last = Some(Last { key, map: None });
            return false;
        }
    }
    let Ok(_building) = BUILDING.try_lock() else {
        return false;
    };
    if let Ok(last) = LAST.lock()
        && let Some(entry) = last.as_ref().filter(|e| e.key == key)
        && let Some(field) = &entry.map
    {
        plan.table = Some(field.clone());
        return true;
    }
    let step = (28500 / w.max(h)).clamp(3, 32) as u64;
    let row = (w as usize).next_multiple_of(8);
    let n = row * h as usize;
    // Extra row plus alignment padding are not part of the actual picture.
    let len = n / 2 + row;
    let mut inp = Vec::<u128>::new();
    let mut out = Vec::<u128>::new();
    if inp.try_reserve_exact(len).is_err() || out.try_reserve_exact(len).is_err() {
        return false;
    }
    inp.resize(len, 0);
    out.resize(len, 0);
    // SAFETY: these spans are aligned and fully contained in their owners.
    let input = unsafe { std::slice::from_raw_parts_mut(inp.as_mut_ptr().cast::<u64>(), n) };
    for y in 0..h as usize {
        for x in 0..w as usize {
            input[y * row + x] = if diffusion {
                32768
                    | ((2048 + x as u64 * step) << 16)
                    | ((2048 + y as u64 * step) << 32)
                    | (16384u64 << 48)
            } else {
                32768 | ((24576 + x as u64) << 16) | ((24576 + y as u64) << 32) | (24576u64 << 48)
            };
        }
    }
    let (mut ia, mut ob) = (*a, *b);
    ia.data = inp.as_mut_ptr().cast();
    ob.data = out.as_mut_ptr().cast();
    ia.rowbytes = (row * 8) as i32;
    ob.rowbytes = ia.rowbytes;
    // SAFETY: the local surfaces and callback table live through this call.
    let mut cb = unsafe { *l.cb };
    cb.checkin_layer_pixels = Some(local_checkin);
    let test = Lease {
        src: &mut ia,
        dst: &mut ob,
        cb: &cb,
        ..l
    };
    if call.with_lease(test) != 0 {
        return false;
    }
    let out = unsafe { std::slice::from_raw_parts(out.as_ptr().cast::<u64>(), n) };
    let basic = plan.args[0] == 3.;
    drop(inp);
    let mut field = Vec::new();
    if field.try_reserve_exact(w as usize * h as usize).is_err() {
        return false;
    }
    let mut real = 0;
    for (cy, line) in out.chunks_exact(row).enumerate() {
        for (cx, &code) in line[..w as usize].iter().enumerate() {
            if diffusion {
                let sx = (((code >> 16) & 65535).saturating_sub(2048) + step / 2) / step;
                let sy = (((code >> 32) & 65535).saturating_sub(2048) + step / 2) / step;
                if sx.abs_diff(cx as u64) > 42 || sy.abs_diff(cy as u64) > 42 {
                    return false;
                }
                let x = sx.min((w - 1) as u64);
                let y = sy.min((h - 1) as u64);
                field.push(x | (y << 32));
                real += 1;
                continue;
            }
            let alpha = code as u16;
            if alpha == 0 && !basic {
                field.push(0);
                continue;
            }
            let blue = (code >> 48) as i32;
            let x = (code >> 16) as u16 as i32 - blue;
            let y = (code >> 32) as u16 as i32 - blue;
            if alpha != 32768 || (basic && blue != 24576) || x < 0 || x >= w || y < 0 || y >= h {
                return false;
            }
            real += 1;
            field.push(code);
        }
    }
    if real == 0 {
        return false;
    }
    let data: Arc<[u64]> = field.into();
    trace(format_args!("built geometry {w}x{h} type={}", plan.args[0]));
    if let Ok(mut last) = LAST.lock()
        && let Some(e) = last.as_mut().filter(|e| e.key == key)
    {
        e.map = Some(data.clone());
    }
    plan.table = Some(data);
    true
}
