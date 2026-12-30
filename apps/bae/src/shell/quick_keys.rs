//! The keys that open Edit ▸ Quick Apply where somebody else hears them as well: FX Console, which
//! looks at the keyboard itself and opens a window of its own with them, and macOS, which changes
//! the input method with Control+Space and gives it to no program.

use bae_aex::stay::{self, Keys};
use bae_ui::{Chord, LentKeys};
use bae_ui_motion::QUICK_APPLY;
use std::time::{Duration, Instant};

use crate::ui::Workspace;

/// Whose keys they are.
#[derive(Default)]
pub(super) struct QuickKeys {
    /// What FX Console opens its window with, as it was asked last.
    console: Option<Keys>,
    asked: Option<Instant>,
    front: bool,
}

impl QuickKeys {
    /// Lets Quick Apply open with FX Console's keys, too, which plug-ins then do not see, nor the
    /// others that open it; with `own_window` (Preferences) they are FX Console's alone, as long
    /// as it is there. `front`: BAE is. In every round of the loop.
    pub(super) fn follow(&mut self, workspace: &mut Workspace, own_window: bool, front: bool) {
        let came = front && !std::mem::replace(&mut self.front, front);
        if !stay::is_there() {
            (self.console, self.asked) = (None, None);
        } else if came || self.console.is_none() {
            // (The user can have changed them in After Effects meanwhile. One that is just
            // starting is not asked in every round.)
            let since = self.asked.map(|at| at.elapsed());
            if came || since.is_none_or(|since| since > Duration::from_secs(1)) {
                self.asked = Some(Instant::now());
                self.console = stay::console_keys();
            }
        }
        let console = self.console.as_ref().and_then(chord).into_iter().collect();
        let (with, without) = match own_window {
            true => (Vec::new(), console),
            false => (console, Vec::new()),
        };
        workspace.lend_keys(LentKeys {
            action: QUICK_APPLY.to_owned(),
            params: serde_json::json!({"console": true}),
            with,
            without,
        });
        let kept = match own_window {
            true => Vec::new(),
            false => opens(workspace).map(keys).collect(),
        };
        stay::keep_keys(kept);
    }
}

/// The keys that open Quick Apply, its console or all of it.
pub(super) fn opens(workspace: &Workspace) -> impl Iterator<Item = Chord> {
    let bindings = workspace.keymap().bindings.iter();
    let its = bindings.filter(|b| b.action == QUICK_APPLY);
    its.map(|b| b.chord)
}

const MAC: bool = cfg!(target_os = "macos");

/// `keys` as BAE has them. `None`: it knows no such keys (the Windows key).
fn chord(keys: &Keys) -> Option<Chord> {
    if keys.command && !MAC {
        return None;
    }
    Some(Chord {
        key: egui::Key::from_name(&keys.key)?,
        command: if MAC { keys.command } else { keys.ctrl },
        mac_ctrl: MAC && keys.ctrl,
        shift: keys.shift,
        alt: keys.alt,
    })
}

fn keys(chord: Chord) -> Keys {
    Keys {
        ctrl: if MAC { chord.mac_ctrl } else { chord.command },
        shift: chord.shift,
        alt: chord.alt,
        command: MAC && chord.command,
        key: chord.key.name().to_owned(),
    }
}

/// Control+Space where macOS takes it for itself: while Control is down, whether Space is pressed
/// and the window does not hear of it.
#[cfg(target_os = "macos")]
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
