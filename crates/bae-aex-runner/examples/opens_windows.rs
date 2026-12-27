//! An effect for tests (`tests/unseen.rs`) that opens a window and takes the keyboard whatever
//! it is asked for: when it starts, when it draws, in its idle time, and when its button is
//! clicked. While there is a file `BAE_OPENS_WINDOWS_ASKS` names it asks something when it
//! starts, and waits. (Windows only; elsewhere it opens none.) No code of Adobe's.

// (The bindings' constants are signed on Windows.)
#![allow(clippy::unnecessary_cast)]

use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;

use after_effects_sys as ae;

/// # Safety
/// Called by an AE host.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn PluginDataEntryFunction2(
    to: ae::PF_PluginDataPtr,
    has_effect: ae::PF_PluginDataCB2,
    _suites: *mut ae::SPBasicSuite,
    _host: *const c_char,
    _version: *const c_char,
) -> ae::PF_Err {
    let has_effect = has_effect.expect("a host has it");
    // SAFETY: the host's callback, with texts that stay.
    let err = unsafe {
        has_effect(
            to,
            c"Opens Windows".as_ptr().cast(),
            c"BAE Opens Windows".as_ptr().cast(),
            c"BAE".as_ptr().cast(),
            c"EffectMain".as_ptr().cast(),
            i32::from_be_bytes(*b"eFKT") as ae::A_long,
            13,
            28,
            0,
            c"".as_ptr().cast(),
        )
    };
    err as ae::PF_Err
}

/// # Safety
/// `basic` is the host's, whose suites are as they are documented.
unsafe fn suite<T>(basic: *const ae::SPBasicSuite, name: &CStr, version: i32) -> &'static T {
    let mut suite = std::ptr::null();
    // SAFETY: as the caller says.
    unsafe {
        let acquire = (*basic).AcquireSuite.expect("there");
        assert_eq!(acquire(name.as_ptr(), version, &mut suite), 0, "{name:?}");
        &*suite.cast()
    }
}

unsafe extern "C" fn idle(
    _: ae::AEGP_GlobalRefcon,
    _: ae::AEGP_IdleRefcon,
    _: *mut ae::A_long,
) -> ae::A_Err {
    windows::open("BAE idles", 300);
    0
}

/// # Safety
/// Called by an AE host, with the structs of command `cmd`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EffectMain(
    cmd: ae::PF_Cmd,
    in_data: *mut ae::PF_InData,
    out_data: *mut ae::PF_OutData,
    params: ae::PF_ParamList,
    output: *mut ae::PF_LayerDef,
    _extra: *mut c_void,
) -> ae::PF_Err {
    // SAFETY: as the caller says.
    unsafe {
        let (i, o) = (&*in_data, &mut *out_data);
        if cmd as u32 == ae::PF_Cmd_GLOBAL_SETUP as u32 {
            o.my_version = 1 << 19;
            windows::open("BAE starts", 700);
            let asks = std::env::var_os("BAE_OPENS_WINDOWS_ASKS");
            if asks.is_some_and(|f| std::path::Path::new(&f).exists()) {
                windows::ask();
            }
            let (basic, mut id) = (i.pica_basicP, 0);
            let utility: &ae::AEGP_UtilitySuite6 = suite(basic, c"AEGP Utility Suite", 13);
            let register = utility.AEGP_RegisterWithAEGP.expect("there");
            assert_eq!(register(null_mut(), c"Opens Windows".as_ptr(), &mut id), 0);
            let hooks: &ae::AEGP_RegisterSuite5 = suite(basic, c"AEGP Register Suite", 6);
            let hook = hooks.AEGP_RegisterIdleHook.expect("there");
            assert_eq!(hook(id, Some(idle), null_mut()), 0);
        } else if cmd as u32 == ae::PF_Cmd_PARAMS_SETUP as u32 {
            let mut button: ae::PF_ParamDef = std::mem::zeroed();
            button.uu.id = 1;
            button.param_type = ae::PF_Param_BUTTON as _;
            button.flags = ae::PF_ParamFlag_SUPERVISE as _;
            button.u.button_d.u.namesptr = c"Open".as_ptr();
            let name = button.name_do_not_use_directly.iter_mut();
            name.zip(*b"Window").for_each(|(to, from)| *to = from as _);
            let add = i.inter.add_param.expect("a host has it");
            add(i.effect_ref, -1, &mut button);
            o.num_params = 2;
        } else if cmd as u32 == ae::PF_Cmd_USER_CHANGED_PARAM as u32 {
            windows::open("BAE answers", 2000);
        } else if cmd as u32 == ae::PF_Cmd_RENDER as u32 {
            windows::open("BAE draws", 300);
            let (from, to) = (&(**params).u.ld, &*output);
            for y in 0..from.height.min(to.height) as isize {
                let a = from.data.cast::<u8>().offset(y * from.rowbytes as isize);
                let b = to.data.cast::<u8>().offset(y * to.rowbytes as isize);
                std::ptr::copy_nonoverlapping(a, b, from.width.min(to.width) as usize * 4);
            }
        }
    }
    0
}

#[cfg(not(windows))]
mod windows {
    pub fn open(_: &str, _: u64) {}
    pub fn ask() {}
}

#[cfg(windows)]
mod windows {
    use std::ptr::null_mut;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, CreateWindowExW, DestroyWindow, DispatchMessageW, MB_YESNO, MSG,
        MessageBoxW, PM_REMOVE, PeekMessageW, SW_SHOW, SetForegroundWindow, ShowWindow,
        WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW,
    };
    use windows_sys::core::w;

    /// A window with `title`, over all others and with the keyboard, for so many milliseconds.
    pub fn open(title: &str, time: u64) {
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let (nobody, nothing) = (null_mut(), null_mut());
        // SAFETY: a window of a class of the system's, and its messages, on this thread.
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("STATIC"),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                2,
                2,
                480,
                270,
                nobody,
                nothing,
                nothing,
                std::ptr::null(),
            );
            ShowWindow(window, SW_SHOW);
            BringWindowToTop(window);
            SetForegroundWindow(window);
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(time) {
                let mut message: MSG = std::mem::zeroed();
                while PeekMessageW(&mut message, nobody, 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            DestroyWindow(window);
        }
    }

    pub fn ask() {
        let (text, title) = (w!("Is it all right?"), w!("BAE asks"));
        // SAFETY: strings that end with 0.
        unsafe { MessageBoxW(null_mut(), text, title, MB_YESNO) };
    }
}
