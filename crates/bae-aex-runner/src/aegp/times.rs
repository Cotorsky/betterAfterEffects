//! The PF AE Adv Time suite: times written as the project shows them, and how it shows them.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::ffi::{c_char, c_void};
use std::sync::Mutex;

use after_effects_sys as ae;
use bae_aex_host::ipc::CompInfo;

use super::script::idle_comp;
use super::{STUB_SLOTS, Stub, bad, by_name, fresh, ok};
use crate::host::running;

/// The comp whose way of counting it is: the effect's, the active one in idle time.
fn comp() -> Option<CompInfo> {
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let frame = unsafe { running() }.and_then(|c| c.frame.as_ref());
    match frame {
        Some(frame) => frame.comp_info.clone(),
        None => idle_comp(),
    }
}

/// Frames in a second of timecode: 30 at 29.97.
fn base([num, den]: [u32; 2]) -> i64 {
    let fps = f64::from(num) / f64::from(den.max(1));
    (fps.round() as i64).max(1)
}

/// `value`/`scale` seconds as frames, whole ones that have begun.
fn frame_at(value: i64, scale: u32, [num, den]: [u32; 2]) -> i64 {
    let parts = i128::from(scale.max(1)) * i128::from(den.max(1));
    (i128::from(value) * i128::from(num)).div_euclid(parts) as i64
}

/// Frame `frame` as text: a number of five digits, or hours to frames. Drop-frame timecode
/// leaves out the first numbers of each minute but every tenth.
fn written(frame: i64, rate: [u32; 2], frames: bool, drop: bool) -> String {
    if frames {
        return format!("{frame:05}");
    }
    let base = base(rate);
    let whole = base * i64::from(rate[1]) == i64::from(rate[0]);
    let drop = (drop && !whole && [30, 60].contains(&base)).then_some(base / 15);
    let mut f = frame.abs();
    if let Some(d) = drop {
        let minute = base * 60 - d;
        let ten = minute * 10 + d;
        let rest = f % ten;
        f += 9 * d * (f / ten) + d * ((rest - d).max(0) / minute);
    }
    let sep = if drop.is_some() { ';' } else { ':' };
    let s = f / base;
    let sign = if frame < 0 { "-" } else { "" };
    format!(
        "{sign}{}{sep}{:02}{sep}{:02}{sep}{:02}",
        s / 3600,
        s / 60 % 60,
        s % 60,
        f % base
    )
}

/// Writes the time into the plug-in's buffer (of PF_MAX_TIME_LEN bytes, 32).
fn write(
    comp: Option<CompInfo>,
    value: ae::A_long,
    scale: ae::A_u_long,
    lasts: bool,
    out: *mut c_char,
) -> ae::PF_Err {
    if out.is_null() || scale == 0 {
        return bad();
    }
    let comp = comp.unwrap_or_else(|| CompInfo {
        frame_rate: [30, 1],
        ..CompInfo::default()
    });
    let rate = comp.frame_rate;
    // (A length does not begin where the comp's display does.)
    let first = match lasts {
        true => 0.0,
        false => (comp.display_start * f64::from(rate[0]) / f64::from(rate[1].max(1))).round(),
    };
    let frame = frame_at(i64::from(value), scale as u32, rate) + first as i64;
    let text = written(frame, rate, comp.display.frames, comp.display.drop_frame);
    // SAFETY: the plug-in's buffer; the text is ASCII and shorter.
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr().cast(), out, text.len());
        *out.add(text.len()) = 0;
    }
    ok()
}

/// PF_FormatTimeActiveItem.
unsafe extern "C" fn of_the_active(
    value: ae::A_long,
    scale: ae::A_u_long,
    lasts: ae::PF_Boolean,
    out: *mut c_char,
) -> ae::PF_Err {
    write(comp(), value, scale, lasts != 0, out)
}

/// PF_FormatTime: a time of the layer the effect is on, as its comp counts.
unsafe extern "C" fn of_the_layer(
    in_data: *mut ae::PF_InData,
    world: *mut ae::PF_EffectWorld,
    value: ae::A_long,
    scale: ae::A_u_long,
    lasts: ae::PF_Boolean,
    out: *mut c_char,
) -> ae::PF_Err {
    // SAFETY: as called.
    unsafe { of_either(in_data, world, value, scale, 0, lasts, out) }
}

/// PF_FormatTimePlus: the same, of the layer or of the comp.
unsafe extern "C" fn of_either(
    _: *mut ae::PF_InData,
    _: *mut ae::PF_EffectWorld,
    value: ae::A_long,
    scale: ae::A_u_long,
    of_comp: ae::PF_Boolean,
    lasts: ae::PF_Boolean,
    out: *mut c_char,
) -> ae::PF_Err {
    let _ = of_comp;
    write(comp(), value, scale, lasts != 0, out)
}

/// How the project shows times: whether as frames, and the timecode's frames a second.
fn shown() -> (bool, i64, bool) {
    let comp = comp().unwrap_or_default();
    let rate = match comp.frame_rate {
        [0, _] => [30, 1],
        rate => rate,
    };
    (comp.display.frames, base(rate), !comp.display.drop_frame)
}

/// (AE's modes: timecode, frames.)
const TIMECODE: c_char = 0;
const FRAMES: c_char = 1;
const PER_FOOT: i32 = 16;

fn mode(frames: bool) -> c_char {
    if frames { FRAMES } else { TIMECODE }
}

/// PF_GetTimeDisplayPref (versions 3 and 4 of the suite).
unsafe extern "C" fn display(
    out: *mut ae::PF_TimeDisplayPrefVersion3,
    first: *mut ae::A_long,
) -> ae::PF_Err {
    // SAFETY: the plug-in's out values.
    let (Some(out), Some(first)) = (unsafe { fresh(out) }, unsafe { fresh(first) }) else {
        return bad();
    };
    let (frames, base, straight) = shown();
    out.display_mode = mode(frames);
    out.framemax = base as ae::A_long;
    out.frames_per_foot = PER_FOOT as ae::A_long;
    out.frames_start = 0;
    out.nondrop30B = straight.into();
    out.honor_source_timecodeB = 1;
    out.use_feet_framesB = 0;
    *first = 0;
    ok()
}

/// The same (version 2).
unsafe extern "C" fn display2(
    out: *mut ae::PF_TimeDisplayPrefVersion2,
    first: *mut ae::A_long,
) -> ae::PF_Err {
    // SAFETY: the plug-in's out values.
    let (Some(out), Some(first)) = (unsafe { fresh(out) }, unsafe { fresh(first) }) else {
        return bad();
    };
    let (frames, base, straight) = shown();
    out.display_mode = mode(frames);
    out.framemax = base.min(127) as ae::A_char;
    out.frames_per_foot = PER_FOOT as ae::A_char;
    out.frames_start = 0;
    out.nondrop30B = straight.into();
    out.honor_source_timecodeB = 1;
    out.use_feet_framesB = 0;
    *first = 0;
    ok()
}

/// The same (version 1).
unsafe extern "C" fn display1(
    out: *mut ae::PF_TimeDisplayPref,
    first: *mut ae::A_long,
) -> ae::PF_Err {
    // SAFETY: the plug-in's out values.
    let (Some(out), Some(first)) = (unsafe { fresh(out) }, unsafe { fresh(first) }) else {
        return bad();
    };
    let (frames, base, straight) = shown();
    out.time_display_format = mode(frames);
    out.framemax = base.min(127) as ae::A_char;
    out.nondrop30 = straight.into();
    out.frames_per_foot = PER_FOOT as ae::A_char;
    *first = 0;
    ok()
}

/// PF_TimeCountFrames: how many steps go into a time; a begun one counts when it is asked
/// for.
unsafe extern "C" fn count(
    start: *const ae::A_Time,
    step: *const ae::A_Time,
    partial: ae::A_Boolean,
    out: *mut ae::A_long,
) -> ae::PF_Err {
    // SAFETY: the plug-in's times and out value.
    let (Some(start), Some(step), Some(out)) =
        (unsafe { (start.as_ref(), step.as_ref(), fresh(out)) })
    else {
        return bad();
    };
    let whole = i128::from(start.value) * i128::from(step.scale);
    let one = i128::from(step.value) * i128::from(start.scale);
    if one <= 0 {
        return bad();
    }
    let mut n = whole.div_euclid(one);
    if partial != 0 && whole.rem_euclid(one) != 0 {
        n += 1;
    }
    *out = n as ae::A_long;
    ok()
}

static TABLES: Mutex<Vec<(i32, &'static [Stub; STUB_SLOTS])>> = Mutex::new(Vec::new());

pub(super) fn suite(version: i32) -> Option<*const c_void> {
    type E = ae::PF_Err;
    type I = *mut ae::PF_InData;
    type W = *mut ae::PF_EffectWorld;
    type First = *mut ae::A_long;
    type Active = unsafe extern "C" fn(ae::A_long, ae::A_u_long, ae::PF_Boolean, *mut c_char) -> E;
    type Layer =
        unsafe extern "C" fn(I, W, ae::A_long, ae::A_u_long, ae::PF_Boolean, *mut c_char) -> E;
    type Either = unsafe extern "C" fn(
        I,
        W,
        ae::A_long,
        ae::A_u_long,
        ae::PF_Boolean,
        ae::PF_Boolean,
        *mut c_char,
    ) -> E;
    type Count = unsafe extern "C" fn(
        *const ae::A_Time,
        *const ae::A_Time,
        ae::A_Boolean,
        *mut ae::A_long,
    ) -> E;
    type Display1 = unsafe extern "C" fn(*mut ae::PF_TimeDisplayPref, First) -> E;
    type Display2 = unsafe extern "C" fn(*mut ae::PF_TimeDisplayPrefVersion2, First) -> E;
    type Display3 = unsafe extern "C" fn(*mut ae::PF_TimeDisplayPrefVersion3, First) -> E;
    let how = match version {
        1 => slot!(display1, Display1),
        2 => slot!(display2, Display2),
        _ => slot!(display, Display3),
    };
    by_name(
        ae::kPFAdvTimeSuite,
        version,
        &[
            ("PF_FormatTimeActiveItem", slot!(of_the_active, Active)),
            ("PF_FormatTime", slot!(of_the_layer, Layer)),
            ("PF_FormatTimePlus", slot!(of_either, Either)),
            ("PF_GetTimeDisplayPref", how),
            ("PF_TimeCountFrames", slot!(count, Count)),
        ],
        &TABLES,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_as_the_comp_counts() {
        let ntsc = [30000, 1001];
        assert_eq!(written(250, [25, 1], false, false), "0:00:10:00");
        assert_eq!(written(250, [25, 1], true, false), "00250");
        assert_eq!(written(1799, ntsc, false, true), "0;00;59;29");
        assert_eq!(written(1800, ntsc, false, true), "0;01;00;02");
        assert_eq!(written(17982, ntsc, false, true), "0;10;00;00");
        assert_eq!(written(1800, ntsc, false, false), "0:01:00:00");
        assert_eq!(frame_at(-1, 1, [25, 1]), -25);
        assert_eq!(frame_at(1001, 1000, ntsc), 30);
        assert_eq!(frame_at(3, 50, [25, 1]), 1);
    }

    #[test]
    fn steps_are_counted() {
        let t = |value, scale| ae::A_Time { value, scale };
        for (start, step, partial, want) in [
            (t(1, 1), t(1, 25), 0, 25),
            (t(3, 50), t(1, 25), 0, 1),
            (t(3, 50), t(1, 25), 1, 2),
        ] {
            let mut n = -7;
            // SAFETY: locals.
            assert_eq!(unsafe { count(&start, &step, partial, &mut n) }, ok());
            assert_eq!(n, want);
        }
    }
}
