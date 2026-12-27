//! What the PF AE App suite has for plug-ins that draw windows of their own: the fonts of
//! the application's and a window with a bar for long work.

// SDK constants are u32 on macOS and i32 on Windows: casts are uniform.
#![allow(clippy::unnecessary_cast)]

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use after_effects_sys as ae;

use super::{bad, fresh, ok};

/// The interface's font.
const FONT: &str = if cfg!(windows) {
    "Segoe UI"
} else {
    "Lucida Grande"
};

/// PF_GetFontStyleSheet: the font, size and style (1 bold, 2 italic) of a kind of text.
pub(super) unsafe extern "C" fn font(
    sheet: ae::PF_FontStyleSheet,
    name: *mut ae::PF_FontName,
    number: *mut ae::A_short,
    size: *mut ae::A_short,
    style: *mut ae::A_short,
) -> ae::PF_Err {
    let sheet = sheet as i32;
    if !(0..=8).contains(&sheet) {
        return bad();
    }
    let is = |kinds: &[i32]| kinds.contains(&sheet);
    let [bold, italic] = [is(&[2, 5, 7]), is(&[3, 8])];
    // SAFETY: the plug-in's out values, or null.
    unsafe {
        if let Some(name) = fresh(name) {
            for (to, from) in name.font_nameAC.iter_mut().zip(FONT.bytes().chain([0])) {
                *to = from as std::ffi::c_char;
            }
        }
        if let Some(number) = fresh(number) {
            *number = 0;
        }
        if let Some(size) = fresh(size) {
            *size = if is(&[0]) { 13 } else { 11 };
        }
        if let Some(style) = fresh(style) {
            *style = i16::from(bold) + 2 * i16::from(italic);
        }
    }
    ok()
}

/// The windows with a bar that are open: BAE shows none yet, and says so once.
static OPEN: Mutex<Option<HashSet<usize>>> = Mutex::new(None);

fn known(dialog: ae::PF_AppProgressDialogP) -> bool {
    let open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.as_ref()
        .is_some_and(|o| o.contains(&(dialog as usize)))
}

/// PF_CreateNewAppProgressDialog.
pub(super) unsafe extern "C" fn new_progress(
    title: *const ae::A_UTF16Char,
    _cancel: *const ae::A_UTF16Char,
    _endless: ae::PF_Boolean,
    out: *mut ae::PF_AppProgressDialogP,
) -> ae::PF_Err {
    // SAFETY: the plug-in's out value.
    let Some(out) = (unsafe { fresh(out) }) else {
        return bad();
    };
    // SAFETY: the plug-in's NUL-terminated text, or null.
    let title = unsafe { super::idle::name(title.cast(), true) }.unwrap_or_default();
    crate::gaps::not_yet("progress windows");
    eprintln!("bae-aex-runner: the plug-in works on: {title}");
    let made = Box::into_raw(Box::new(0u8));
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.get_or_insert_default().insert(made as usize);
    *out = made.cast();
    ok()
}

/// PF_AppProgressDialogUpdate: nobody cancels.
pub(super) unsafe extern "C" fn update_progress(
    dialog: ae::PF_AppProgressDialogP,
    _: ae::A_long,
    _: ae::A_long,
) -> ae::PF_Err {
    if known(dialog) { ok() } else { bad() }
}

/// PF_DisposeAppProgressDialog.
pub(super) unsafe extern "C" fn end_progress(dialog: ae::PF_AppProgressDialogP) -> ae::PF_Err {
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    if !(open.as_mut()).is_some_and(|o| o.remove(&(dialog as usize))) {
        return bad();
    }
    // SAFETY: made by `new_progress`, and no longer known.
    drop(unsafe { Box::from_raw(dialog.cast::<u8>()) });
    ok()
}
