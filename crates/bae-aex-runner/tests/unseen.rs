//! No window a plug-in opens by itself comes over BAE's or takes the keyboard, with one of
//! BAE's own (`examples/opens_windows.rs`); what the user clicks on opens as ever, and one
//! that waits for them can be seen.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bae_aex_host::ipc::{
    Depth, Dialog, DialogAction, DialogResult, Frame, FrameContext, FrameTime, LayerInfo,
    LayerKind, Rect, Runner, RunnerError,
};
use bae_aex_host::params::ParamValue;
use bae_aex_host::windows;
use bae_platform::unseen::window_of;
use windows_sys::Win32::UI::WindowsAndMessaging as win;

const RUNNER: &str = env!("CARGO_BIN_EXE_bae-aex-runner");

/// The window that has the front, as BAE's has: its title.
const OURS: &str = "BAE's own";

fn title_of(window: windows_sys::Win32::Foundation::HWND) -> String {
    let mut title = [0_u16; 100];
    // SAFETY: writes at most the length of `title`.
    let length = unsafe { win::GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
    String::from_utf16_lossy(&title[..length.max(0) as usize])
}

/// Watches what is in front.
struct Front {
    /// The titles it had, one after the other.
    seen: Arc<Mutex<Vec<String>>>,
    over: Arc<AtomicBool>,
}

impl Front {
    /// With a window of this program in front.
    fn with_ours() -> Self {
        let (seen, over) = (Arc::default(), Arc::new(AtomicBool::new(false)));
        let ready = Arc::new(AtomicUsize::new(0));
        let (open, end) = (ready.clone(), over.clone());
        std::thread::spawn(move || {
            let title: Vec<u16> = OURS.encode_utf16().chain([0]).collect();
            let (none, class) = (std::ptr::null_mut(), windows_sys::core::w!("STATIC"));
            let style = win::WS_OVERLAPPEDWINDOW | win::WS_VISIBLE;
            // SAFETY: a window of a class of the system's, and its messages, on this thread.
            unsafe {
                let window = win::CreateWindowExW(
                    0,
                    class,
                    title.as_ptr(),
                    style,
                    300,
                    300,
                    600,
                    400,
                    none,
                    none,
                    none,
                    std::ptr::null(),
                );
                open.store(window as usize, Ordering::Relaxed);
                while !end.load(Ordering::Relaxed) {
                    let mut message: win::MSG = std::mem::zeroed();
                    while win::PeekMessageW(&mut message, none, 0, 0, win::PM_REMOVE) != 0 {
                        win::DispatchMessageW(&message);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        });
        wait("a window", || ready.load(Ordering::Relaxed) != 0);
        let window = ready.load(Ordering::Relaxed) as windows_sys::Win32::Foundation::HWND;
        wait("the front", || {
            // SAFETY: the window above; it is there until `over`.
            unsafe {
                win::SetForegroundWindow(window);
                win::GetForegroundWindow() == window
            }
        });
        let front = Front { seen, over };
        let (seen, over) = (front.seen.clone(), front.over.clone());
        std::thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                // SAFETY: gives a window or null.
                let title = title_of(unsafe { win::GetForegroundWindow() });
                let mut seen: std::sync::MutexGuard<'_, Vec<String>> = seen.lock().unwrap();
                if seen.last() != Some(&title) {
                    seen.push(title);
                }
                drop(seen);
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        front
    }

    fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
    }
}

fn wait(what: &str, mut is: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is() {
        assert!(Instant::now() < end, "{what} did not come");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn layer() -> LayerInfo {
    LayerInfo {
        start: 0.0,
        in_point: 0.0,
        out_point: 1.0,
        stretch: 1.0,
        draft: false,
        pixel_aspect: 1.0,
        duration: 1.0,
        adjustment: false,
        three_d: false,
        solid: true,
        bounds: [0.0, 0.0, 16.0, 4.0],
        comp_background: [0.0; 3],
        to_world: None,
        kind: LayerKind::Av,
        id: 1,
    }
}

const AT: FrameTime = FrameTime {
    time: 0,
    step: 1,
    scale: 30,
};

fn draw(runner: &mut Runner) {
    let (width, height) = (16, 4);
    let frame = Frame {
        width,
        height,
        origin: [0, 0],
        depth: Depth::Eight,
        scale: 1.0,
        output: Rect::sized(width, height),
        asked: None,
        layer: layer(),
        linear: false,
    };
    let input: Vec<u8> = (0..=255).collect();
    let context = FrameContext::default();
    let drawn = runner.render(
        1,
        AT,
        &[ParamValue::None],
        frame,
        &input,
        &[],
        &[],
        &context,
    );
    assert_eq!(drawn.unwrap(), input);
}

fn ask(
    runner: &mut Runner,
    plugin: &Path,
    action: DialogAction,
) -> Result<DialogResult, RunnerError> {
    let dialog = Dialog {
        action,
        instance: 1,
        owner: 0,
        at: AT,
        layer: layer(),
        values: vec![ParamValue::None],
        controls: Default::default(),
        comp: Vec::new(),
        context: FrameContext::default(),
    };
    let script = &mut |_: &str| (Err("no scripts here".to_owned()), 0);
    let (plugin, pick) = (plugin.to_owned(), &mut |_: &str, _| None);
    runner.dialog(plugin, 0, dialog, |_, _| None, pick, script)
}

#[test]
fn only_windows_the_user_asked_for_are_seen() {
    let folder = std::env::temp_dir().join(format!("bae-aex-unseen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let plugin: PathBuf = folder.join("opens_windows.aex");
    let library = libloading::library_filename("opens_windows");
    let library = Path::new(RUNNER).with_file_name("examples").join(library);
    std::fs::copy(library, &plugin).unwrap();
    let asks = folder.join("asks");
    // SAFETY: nothing else reads them yet.
    unsafe { std::env::set_var("BAE_OPENS_WINDOWS_ASKS", &asks) };
    windows::watch(|| {});
    let front = Front::with_ours();
    let start = || Runner::start_for(Path::new(RUNNER), &plugin).unwrap();

    // It opens one and wants the front when it is read, when it starts to draw, with each
    // frame and in its idle time.
    let began = Instant::now();
    assert_eq!(start().describe(&plugin).unwrap().len(), 1);
    assert!(began.elapsed() > Duration::from_millis(700));
    let mut runner = start();
    assert!(runner.is_unseen());
    let its = Arc::new(Mutex::new(Vec::new()));
    let (pid, seen, over) = (runner.pid(), its.clone(), front.over.clone());
    let watches = std::thread::spawn(move || {
        while !over.load(Ordering::Relaxed) {
            seen.lock().unwrap().extend(window_of(pid, false));
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    runner.load(&plugin, 0).unwrap();
    draw(&mut runner);
    draw(&mut runner);
    let script = &mut |_: &str| (Err("no scripts here".to_owned()), 0);
    let began = Instant::now();
    runner.idle(None, 1, script).unwrap();
    assert!(began.elapsed() > Duration::from_millis(300), "no idle hook");
    // Nor when the user changes something: only if that opens one BAE is told, and starts
    // the plug-in where the user is.
    ask(&mut runner, &plugin, DialogAction::Update).unwrap();
    runner.set_clicked(true);
    let opened = ask(&mut runner, &plugin, DialogAction::Changed(0));
    assert!(matches!(opened, Err(RunnerError::Unseen)), "{opened:?}");
    assert!(!runner.alive());
    assert_eq!(front.seen(), [OURS]);
    assert_eq!(*its.lock().unwrap(), []);

    // One that asks something waits for the user, and says what.
    std::fs::write(&asks, "").unwrap();
    let read = || {
        let (runner, plugin) = (start(), plugin.clone());
        std::thread::spawn(move || {
            let mut runner = runner;
            (
                runner.describe(&plugin).map(|e| e.len()),
                runner.is_unseen(),
            )
        })
    };
    let reads = read();
    wait("a question", || !windows::waiting().is_empty());
    let waiting = windows::waiting();
    assert_eq!(waiting[0].plugin, plugin);
    assert!(waiting[0].says.contains("Is it all right?"), "{waiting:?}");
    std::thread::sleep(Duration::from_secs(1));
    assert!(!reads.is_finished());
    assert_eq!(front.seen(), [OURS]);
    // They want to see it: it asks again, in front of them.
    windows::show(&plugin);
    let (read_it, _) = reads.join().unwrap();
    assert!(matches!(read_it, Err(RunnerError::Unseen)), "{read_it:?}");
    assert_eq!(windows::waiting(), []);
    let reads = read();
    let asked = || front.seen().iter().any(|t| t == "BAE asks");
    wait("the question in front", asked);
    // SAFETY: the window in front; "Yes" is chosen.
    unsafe {
        let window = win::GetForegroundWindow();
        assert_eq!(title_of(window), "BAE asks");
        win::PostMessageW(window, win::WM_COMMAND, win::IDYES as usize, 0);
    }
    let (read_it, unseen) = reads.join().unwrap();
    assert_eq!((read_it.unwrap(), unseen), (1, false));
    assert_eq!(windows::waiting(), []);
    std::fs::remove_file(&asks).unwrap();
    assert!(start().is_unseen(), "that once only");

    // What the user clicked on is seen.
    let mut runner = Runner::start_for_user(Path::new(RUNNER), &plugin).unwrap();
    ask(&mut runner, &plugin, DialogAction::Button(0)).unwrap();
    assert!(
        front.seen().iter().any(|t| t == "BAE answers"),
        "{:?}",
        front.seen()
    );

    drop(front);
    watches.join().unwrap();
    drop(runner);
    let _ = std::fs::remove_dir_all(&folder);
}
