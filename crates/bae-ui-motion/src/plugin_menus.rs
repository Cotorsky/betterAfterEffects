//! The commands AE's general plug-ins put into the menus (AEGP_InsertMenuCommand), where AE has
//! them: in the menu the plug-in named, at its top or bottom, by its name among the others, or
//! below one of AE's own commands. Chosen, a command runs in the plug-in's process
//! ([`bae_aex::stay`]).

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use bae_app::{Owner, Registry};
use bae_catalog::{self as catalog, Node};
use bae_ui::menu::{MenuItemSpec, MenuPos};
use bae_ui::{ActionHandler, Invocation, PanelContext};
use serde_json::json;

const CHOOSE: &str = "motion.plugin.command";
/// How the ids of the menu items begin.
const ITEM: &str = "motion.plugin.command.";

/// Where AE's menu `menu` (AEGP_MenuID) is.
fn path_of(menu: i32) -> &'static [&'static str] {
    match menu {
        1 => &["Help"],
        2 => &["File"],
        3 => &["Edit"],
        4 => &["Composition"],
        5 => &["Layer"],
        6 => &["Effect"],
        9 => &["Animation", "Keyframe Assistant"],
        10 => &["File", "Import"],
        11 => &["Composition", "Save Frame As"],
        // (On a Mac AE's settings are elsewhere, and nobody looks for a plug-in there.)
        12 if cfg!(windows) => &["Edit", "Preferences"],
        12 => &["Edit"],
        13 => &["File", "Export"],
        14 => &["Animation"],
        15 => &["Edit", "Purge"],
        16 => &["File", "New"],
        // Window and its floating ones, and what is none.
        _ => &["Window"],
    }
}

/// The entries of the menu at `path`, and the places of the menus on the way.
fn menu_at(path: &[&str]) -> Option<(&'static [Node], Vec<MenuPos>)> {
    let (top, below) = path.split_first()?;
    let mut nodes = catalog::menus().iter().find(|(t, _)| t == top)?.1;
    let mut places = vec![MenuPos::new(i32::MAX, i32::MAX)];
    for title in below {
        let (sub, place) = places_in(nodes).find_map(|(node, place)| match node {
            Node::Submenu(sub) if sub.title == *title && sub.platform.current() => {
                Some((sub, place))
            }
            _ => None,
        })?;
        nodes = sub.children;
        places.push(place);
    }
    Some((nodes, places))
}

/// `nodes` with their places, as [`crate::menus`] counts them.
fn places_in(nodes: &'static [Node]) -> impl Iterator<Item = (&'static Node, MenuPos)> {
    let mut group = 0;
    nodes.iter().zip(1..).map(move |(node, order)| {
        let place = MenuPos::new(group, order);
        group += i32::from(matches!(node, Node::Separator));
        (node, place)
    })
}

/// Where a command goes in a menu with `nodes`: `after` as AE has it, the `nth` of the
/// plug-ins'.
fn place(nodes: &'static [Node], after: i32, nth: i32) -> MenuPos {
    let last = places_in(nodes).last().map_or(0, |(_, p)| p.group);
    let bottom = MenuPos::new(last, 10_000 + nth);
    match after {
        0 => MenuPos::new(0, nth - 10_000),
        -1 => bottom,
        // By its name, where the menu goes by names.
        -2 => {
            let sorted = |(node, place): (&Node, MenuPos)| {
                matches!(node, Node::Item(it) if it.sorted).then_some(place.group)
            };
            let group = places_in(nodes).find_map(sorted);
            group.map_or(bottom, |g| MenuPos::new(g, nth).sorted())
        }
        // (Of the same place, what comes later is below.)
        number => {
            let below = |(node, place): (&Node, MenuPos)| {
                matches!(node, Node::Item(it) if it.ae as i64 == i64::from(number)).then_some(place)
            };
            places_in(nodes).find_map(below).unwrap_or(bottom)
        }
    }
}

fn items(menus: &[bae_aex::stay::Menu]) -> Vec<(String, MenuItemSpec)> {
    let mut out = Vec::new();
    for (of, menu) in menus.iter().enumerate() {
        for (nth, c) in menu.commands.iter().enumerate() {
            let path = path_of(c.menu);
            let Some((nodes, mut at)) = menu_at(path) else {
                continue;
            };
            at.push(place(nodes, c.after, nth as i32));
            let (plugin, id) = (menu.plugin.clone(), c.id);
            let checked = plugin.clone();
            let spec = MenuItemSpec::new(path, c.name.trim(), CHOOSE)
                .params(json!({ "plugin": menu.plugin, "id": id }))
                .workspace(crate::menus::WORKSPACE)
                .at(at)
                .beside_its_namesakes()
                .enabled_when(move |_| bae_aex::stay::state(&plugin, id).0)
                .checked_when(move |_| bae_aex::stay::state(&checked, id).1);
            out.push((format!("{ITEM}{of}.{nth}"), spec));
        }
    }
    out
}

/// Has `menu` show the commands plug-ins have now, if they are others than last time.
pub fn refresh(menu: &Registry<MenuItemSpec>, owner: &Owner) {
    static SHOWN: AtomicU64 = AtomicU64::new(0);
    if bae_aex::stay::menus_number() == SHOWN.load(Ordering::Relaxed) {
        return;
    }
    let (number, menus) = bae_aex::stay::menus();
    SHOWN.store(number, Ordering::Relaxed);
    let old = menu.snapshot();
    let old = old.iter().map(|e| e.id().to_string());
    let old: Vec<String> = old.filter(|id| id.starts_with(ITEM)).collect();
    menu.batch(|tx| {
        for id in &old {
            tx.unregister(id);
        }
        for (id, spec) in items(&menus) {
            let _ = tx.register(owner.clone(), id, spec);
        }
    });
}

/// Runs the commands.
pub(crate) struct PluginCommands;

impl ActionHandler for PluginCommands {
    fn actions(&self) -> Vec<String> {
        vec![CHOOSE.to_owned()]
    }

    fn workspace(&self) -> Option<&str> {
        Some(crate::menus::WORKSPACE)
    }

    fn handle(&self, inv: &Invocation, _: &mut PanelContext<'_>) -> bool {
        let plugin = inv.params.get("plugin").and_then(|p| p.as_str());
        let id = inv.params.get("id").and_then(serde_json::Value::as_i64);
        let (Some(plugin), Some(id)) = (plugin, id) else {
            return false;
        };
        bae_aex::stay::choose(Path::new(plugin), id as i32);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use bae_aex::stay::MenuCommand;

    /// A command is where AE puts it: in the menu and at the place the plug-in named.
    #[test]
    fn commands_are_where_ae_has_them() {
        let command = |id, name: &str, menu, after| MenuCommand {
            id,
            name: name.into(),
            menu,
            after,
            enabled: true,
            checked: false,
        };
        // Below Info (524298), at the bottom of the Edit menu, at the top of the Layer menu.
        let menus = [bae_aex::stay::Menu {
            plugin: PathBuf::from("/x/One.plugin"),
            commands: vec![
                command(1, "One", 7, -2),
                command(2, "Two", 7, 524_298),
                command(3, "Three", 3, -1),
                command(4, "Four", 5, 0),
                command(5, "Five", 10, -1),
                command(6, "Six", 99, -1),
            ],
        }];
        let all = items(&menus);
        let of = |nth: usize| &all[nth].1;
        assert_eq!(all.len(), 6);
        assert_eq!(of(0).path, ["Window"]);
        assert!(of(0).levels[1].sorted);
        let (nodes, _) = menu_at(&["Window"]).unwrap();
        let info = places_in(nodes)
            .find(|(n, _)| matches!(n, Node::Item(it) if it.title == "Info"))
            .unwrap()
            .1;
        assert_eq!((of(1).group, of(1).order), (info.group, info.order));
        assert_eq!(of(2).path, ["Edit"]);
        assert!(of(2).order > 1000 && of(3).order < 0);
        assert_eq!(of(4).path, ["File", "Import"]);
        assert_eq!(of(4).levels.len(), 3);
        assert_eq!(of(5).path, ["Window"]);
        let path = menus[0].plugin.to_str();
        assert_eq!(of(0).params["plugin"].as_str(), path);
    }
}
