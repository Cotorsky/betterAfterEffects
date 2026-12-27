//! How far an update is: `state.json` where the new version waits. It outlives crashes and
//! power cuts; whoever starts next reads how to go on.

use std::fs::{File, TryLockError};
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::Problem;
use crate::patience::patiently;
use crate::place::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The new version waits, checked.
    Ready,
    /// Its files are being put in place. The old ones are all kept.
    Swapping,
    /// It is in place and has not shown a window yet.
    Trying,
    /// It works.
    Good,
    /// The old one is being put back.
    Returning,
    /// The old one is back.
    Back,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub from: String,
    pub to: String,
    pub phase: Phase,
    /// The files of the package ([`crate::Kind::Folder`]), the program last.
    #[serde(default)]
    pub files: Vec<String>,
    /// Those of them that were not there before.
    #[serde(default)]
    pub added: Vec<String>,
    /// How often the new version was started since it is in place.
    #[serde(default)]
    pub starts: u32,
    /// How often it was tried to put the old one back.
    #[serde(default)]
    pub returns: u32,
    /// Why the old one is back.
    #[serde(default)]
    pub why: Option<Problem>,
}

impl Place {
    pub(crate) fn state_file(&self) -> PathBuf {
        self.waiting.join("state.json")
    }

    /// Held by the step between two versions as long as it goes on ([`crate::step`]); let go of
    /// by the system however it ends. `None`: another one holds it.
    pub(crate) fn hold(&self) -> io::Result<Option<File>> {
        let mut open = File::options();
        // (Windows locks only what is open for reading or writing, not for appending alone.)
        let file = open
            .create(true)
            .read(true)
            .append(true)
            .open(self.waiting.join("lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    pub fn state(&self) -> Option<State> {
        let bytes = patiently(|| std::fs::read(self.state_file())).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub(crate) fn set_state(&self, state: &State) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(state)?;
        patiently(|| bae_platform::settings::write_atomic(&self.state_file(), &bytes))
    }

    /// Nothing is left of any update. What a program still runs from stays until the next
    /// time, and so does the state, which says that it may go.
    pub(crate) fn clear(&self) {
        let mut all = true;
        for entry in std::fs::read_dir(&self.waiting)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path != self.state_file() {
                let gone = match path.is_dir() {
                    true => std::fs::remove_dir_all(&path),
                    false => std::fs::remove_file(&path),
                };
                all &= gone.is_ok();
            }
        }
        if all {
            let _ = std::fs::remove_file(self.state_file());
            let _ = std::fs::remove_dir(&self.waiting);
        }
    }
}
