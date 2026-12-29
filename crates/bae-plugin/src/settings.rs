//! What the user decided about plug-ins, from one start to the next.

use std::collections::BTreeSet;
use std::path::Path;

use bae_platform::settings::{SettingsFile, VersionedSettings};
use serde::{Deserialize, Serialize};

/// `plugins.json` beside the preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginSettings {
    /// Plug-ins that are there and are not loaded, by id (whatever the version).
    pub disabled: BTreeSet<String>,
}

impl VersionedSettings for PluginSettings {
    const KIND: &'static str = "plugins";
    const VERSION: u32 = 1;
}

impl PluginSettings {
    /// The file, `config` being where the settings are.
    pub fn file(config: &Path) -> SettingsFile<Self> {
        SettingsFile::new(config.join("plugins.json"))
    }
}
