//! Control+Space opens the console of Edit ▸ Quick Apply also where macOS changes the input method
//! with it and gives it to no program.

use bae_ui::Chord;
use bae_ui_motion::QUICK_APPLY;

use crate::ui::Workspace;

/// The keys that open Quick Apply, its console or all of it.
pub(super) fn opens(workspace: &Workspace) -> impl Iterator<Item = Chord> {
    let bindings = workspace.keymap().bindings.iter();
    let its = bindings.filter(|b| b.action == QUICK_APPLY);
    its.map(|b| b.chord)
}

/// Control+Space where macOS takes it for itself: while Control is down, whether Space is pressed
/// and the window does not hear of it.
pub(super) mod taken {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    static CAME: AtomicBool = AtomicBool::new(false);
    static AWAY: AtomicBool = AtomicBool::new(false);
    static LOOKS: AtomicBool = AtomicBool::new(false);

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state: i32) -> u64;
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    }

    fn control_is_down() -> bool {
        // kCGEventSourceStateCombinedSessionState, kCGEventFlagMaskControl.
        // SAFETY: a pure query of the keyboard; no pointers involved.
        unsafe { CGEventSourceFlagsState(0) & (1 << 18) != 0 }
    }

    fn space_is_down() -> bool {
        // kVK_Space. SAFETY: as above.
        unsafe { CGEventSourceKeyState(0, 49) }
    }

    /// The window got the key.
    pub fn came() {
        CAME.store(true, Ordering::Relaxed);
    }

    /// Another program is in front (or the screen is locked): what is pressed is not for BAE.
    pub fn away() {
        AWAY.store(true, Ordering::Relaxed);
    }

    /// Control went down in BAE's window: until it is up again, or [`away`] is said, `then` runs
    /// should Space be pressed and [`came`] not be said. (Asking what is down is no listening to
    /// the keyboard: macOS wants no permission for it.)
    pub fn look(then: impl FnOnce() + Send + 'static) {
        if LOOKS.swap(true, Ordering::Relaxed) {
            return;
        }
        CAME.store(false, Ordering::Relaxed);
        AWAY.store(false, Ordering::Relaxed);
        let look = move || {
            let begun = Instant::now();
            let away = || AWAY.load(Ordering::Relaxed);
            while control_is_down() && !away() && begun.elapsed() < Duration::from_secs(10) {
                if space_is_down() {
                    std::thread::sleep(Duration::from_millis(100));
                    if !CAME.load(Ordering::Relaxed) && !away() {
                        then();
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            LOOKS.store(false, Ordering::Relaxed);
        };
        let thread = std::thread::Builder::new().name("control-space".into());
        if thread.spawn(look).is_err() {
            LOOKS.store(false, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_the_same_on_both_sides() {
        for text in [
            "Ctrl+Space",
            "Cmd+Enter",
            "Shift+Tab",
            "Alt+Shift+F5",
            "Cmd+A",
        ] {
            let own = Chord::parse(text).unwrap();
            assert_eq!(chord(&keys(own)), Some(own), "{text}");
        }
        let ctrl_space = Keys {
            ctrl: true,
            key: "Space".into(),
            ..Default::default()
        };
        assert_eq!(chord(&ctrl_space), Chord::parse("Ctrl+Space").ok());
        assert_eq!(keys(Chord::parse("Ctrl+Space").unwrap()), ctrl_space);
    }
}
