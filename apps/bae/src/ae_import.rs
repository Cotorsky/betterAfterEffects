//! "Import from After Effects": what of After Effects' settings is made BAE's, and how it
//! is put back. Each import is written down in `<state>/ae-import.json`. Putting back
//! leaves alone what the user has changed again since.

use std::collections::BTreeMap;
use std::io;

use bae_platform::{AppDirs, SettingsFile, VersionedSettings};
use bae_prefs::PrefsStore;
use bae_ui::keymap::KeymapOverrides;
use bae_ui::presets::AE_KEYMAP;
use bae_ui::workbench::{ShortcutsInUse, Workbench};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What one import changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Import {
    /// `After Effects 2026 (26.2)`.
    pub from: String,
    /// Seconds since 1970.
    pub at: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub preferences: BTreeMap<String, Changed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcuts: Option<Shortcuts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Workspaces>,
}

/// A preference before and after.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Changed {
    /// `null`: BAE chose it itself.
    pub before: Value,
    pub after: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shortcuts {
    pub before: ShortcutsInUse,
    pub after: ShortcutsInUse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workspaces {
    /// The one that was in front.
    pub before: String,
    /// Those made.
    pub made: Vec<String>,
}

/// Every import that has not been put back, the last one last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct Imports(Vec<Import>);

impl VersionedSettings for Imports {
    const KIND: &'static str = "bae-ae-import";
    const VERSION: u32 = 1;
}

/// Where the imports are written down.
#[derive(Clone, Debug)]
pub struct Records(SettingsFile<Imports>);

impl Records {
    pub fn new(dirs: &AppDirs) -> Self {
        Records(SettingsFile::new(dirs.state_file("ae-import.json")))
    }

    /// The last import, which is the one to be put back.
    pub fn last(&self) -> Option<Import> {
        self.0.load().value.0.pop()
    }

    pub fn add(&self, import: Import) -> io::Result<()> {
        let mut all = self.0.load().value;
        all.0.push(import);
        self.0.save(&all)
    }

    /// Takes the last one away: it has been put back.
    pub fn remove_last(&self) -> io::Result<()> {
        let mut all = self.0.load().value;
        all.0.pop();
        self.0.save(&all)
    }
}

/// Changes the preferences `values`, by key; what that changed is put into `import`.
pub fn take_preferences(
    store: &PrefsStore,
    values: impl IntoIterator<Item = (&'static str, Value)>,
    import: &mut Import,
) -> io::Result<()> {
    let before = store.current();
    let mut prefs = (*before).clone();
    let mut keys = Vec::new();
    for (key, value) in values {
        if prefs.set(key, value) {
            keys.push(key);
        }
    }
    // (One can change others: the grid's colors, an expression editor theme.)
    let (old, new) = (before.to_json(), prefs.to_json());
    for (key, after) in &new {
        if old.get(key) != Some(after) {
            let before = old.get(key).cloned().unwrap_or(Value::Null);
            let after = after.clone();
            let changed = Changed { before, after };
            import.preferences.insert(key.clone(), changed);
        }
    }
    store.set(prefs)
}

/// Puts the preferences back; the keys of those the user has changed since, which stay.
pub fn put_back_preferences(store: &PrefsStore, import: &Import) -> io::Result<Vec<String>> {
    let mut values = store.current().to_json();
    let mut kept = Vec::new();
    for (key, changed) in &import.preferences {
        if values.get(key) != Some(&changed.after) {
            kept.push(key.clone());
        } else if changed.before.is_null() {
            values.remove(key);
        } else {
            values.insert(key.clone(), changed.before.clone());
        }
    }
    store.set(store.current().with_values(&values))?;
    Ok(kept)
}

/// Makes AE's shortcuts called `name` those in use, `changes` being what is different from
/// AE's own.
pub fn take_shortcuts(
    workbench: &mut Workbench,
    name: &str,
    changes: KeymapOverrides,
    import: &mut Import,
) -> io::Result<()> {
    let before = workbench.shortcuts_in_use(AE_KEYMAP);
    workbench.add_shortcuts(AE_KEYMAP, name, changes)?;
    let after = workbench.shortcuts_in_use(AE_KEYMAP);
    import.shortcuts = Some(Shortcuts { before, after });
    Ok(())
}

/// Puts the shortcuts back; `false`: the user has changed them since, and they stay.
pub fn put_back_shortcuts(workbench: &mut Workbench, import: &Import) -> io::Result<bool> {
    let Some(shortcuts) = &import.shortcuts else {
        return Ok(true);
    };
    if workbench.shortcuts_in_use(AE_KEYMAP) != shortcuts.after {
        return Ok(false);
    }
    workbench.use_shortcuts(AE_KEYMAP, shortcuts.before.clone());
    if let Some(made) = &shortcuts.after.preset {
        workbench.delete_shortcuts(AE_KEYMAP, made)?;
    }
    Ok(true)
}

/// Takes the workspaces made away again and goes back to the one that was in front.
pub fn put_back_workspaces(workbench: &mut Workbench, import: &Import) {
    let Some(workspaces) = &import.workspaces else {
        return;
    };
    let made = |id: &str| workspaces.made.iter().any(|m| m == id);
    if made(workbench.active_workspace()) && !workbench.switch_workspace(&workspaces.before) {
        let mut all = workbench.workspaces().map(|(id, _)| id.to_owned());
        let other = all.find(|id| !made(id));
        if let Some(other) = other {
            workbench.switch_workspace(&other);
        }
    }
    for id in &workspaces.made {
        workbench.delete_workspace(id);
    }
    workbench.save_soon();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_are_taken_and_put_back() {
        let store = PrefsStore::default();
        let mut mine = (*store.current()).clone();
        mine.set("previews.idle_delay_before_caching", 3);
        store.set(mine.clone()).unwrap();
        let mut import = Import::default();
        let values = [
            ("project.auto_save_interval_minutes", Value::from(20)),
            ("previews.idle_delay_before_caching", 8.into()),
            // (Its two colors come with it.)
            (
                "grids_guides.transparency_grid_colors_preset",
                "dark".into(),
            ),
            // The computer's own until now.
            ("disk.max_disk_cache_size_gb", 22.into()),
            ("appearance.show_tool_tips", true.into()),
        ];
        take_preferences(&store, values, &mut import).unwrap();
        let now = store.current();
        assert_eq!(now.int("project.auto_save_interval_minutes"), 20);
        assert_eq!(now.str("grids_guides.transparency_grid_color_1"), "#333333");
        assert_eq!(now.explicit_disk_limit_gb(), Some(22));
        assert!(!import.preferences.contains_key("appearance.show_tool_tips"));
        assert_eq!(import.preferences.len(), 6);

        // It is the same after BAE was closed.
        let text = serde_json::to_string(&import).unwrap();
        let import: Import = serde_json::from_str(&text).unwrap();
        // What the user has changed since stays.
        let mut since = (*store.current()).clone();
        since.set("project.auto_save_interval_minutes", 10);
        store.set(since).unwrap();
        let kept = put_back_preferences(&store, &import).unwrap();
        assert_eq!(kept, ["project.auto_save_interval_minutes"]);
        mine.set("project.auto_save_interval_minutes", 10);
        assert_eq!(store.current().to_json(), mine.to_json());
        assert_eq!(store.current().explicit_disk_limit_gb(), None);
    }

    #[test]
    fn imports_are_written_down_one_after_the_other() {
        let root = tempfile::tempdir().unwrap();
        let records = Records::new(&AppDirs::under_root(root.path().to_owned()));
        assert_eq!(records.last(), None);
        let import = |from: &str| Import {
            from: from.into(),
            ..Import::default()
        };
        records.add(import("one")).unwrap();
        records.add(import("two")).unwrap();
        assert_eq!(records.last(), Some(import("two")));
        records.remove_last().unwrap();
        assert_eq!(records.last(), Some(import("one")));
        records.remove_last().unwrap();
        assert_eq!(records.last(), None);
    }
}
