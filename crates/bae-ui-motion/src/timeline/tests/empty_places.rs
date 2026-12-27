//! The empty places of the Timeline, clicked one by one as in After Effects 26
//! (Windows, `docs/reference/ae/interaction/empty-places.md`).

use super::*;
use crate::timeline::{Column, ROW_H, SW};

/// A solid from 2 to 7 s, all of it open, under another one. Its rows from the
/// top: the layer, Masks, Mask 1, Effects, Tint, Transform, then the properties,
/// the second line of Opacity its expression.
struct Scene {
    h: H,
    tl: TimelinePanel,
    /// What each row is called (`Position`, `Expression: Opacity` …).
    rows: Vec<String>,
}

const BASE: &str = "Base";
const OTHER: &str = "Other";
const BELOW: &str = "below the rows";

impl Scene {
    fn new() -> Self {
        let mut h = H::new();
        let (comp, layer) = (h.comp.clone(), h.layer.clone());
        let second = path(&h.run("layer.create", json!({"comp": comp, "kind": "solid"}))["path"]);
        h.run("layer.set_name", json!({"layer": second, "name": OTHER}));
        let span = json!({"layers": [layer, second], "in_point": Time::from_seconds(2.0), "out_point": Time::from_seconds(7.0)});
        h.run("layer.trim", span);
        h.keys(POS, &[(3.0, vec3(10.0, 0.0)), (5.0, vec3(90.0, 0.0))]);
        let expression = json!({"path": layer, "attr": "transform:opacity", "source": "50 + 1"});
        h.run("attr.set_expression", expression);
        let mask =
            json!({"layer": layer, "kind": "rect", "position": [10.0, 10.0], "size": [20.0, 20.0]});
        h.run("mask.create", mask);
        let mut builder = bae_app::AppBuilder::new();
        builder.add_module(bae_effects::EffectsModule);
        let effects = builder.build().get_registry::<bae_model::EffectDef>();
        bae_motion::effect::register_effect_commands(&mut h.reg, effects.unwrap());
        h.run(
            "effect.apply",
            json!({"layers": [layer], "match_name": "ADBE Tint"}),
        );
        h.run("layer.set_name", json!({"layer": layer, "name": BASE}));
        let mut tl = TimelinePanel::default();
        tl.columns.layer_names = true;
        for c in [Column::Modes, Column::Parent] {
            if !tl.column_visible(c) {
                tl.columns.toggle(c);
            }
        }
        tl.expanded.insert(layer.to_string());
        for group in ["masks", "effects", "transform"] {
            tl.expanded.insert(format!("{layer}#{group}"));
        }
        h.width = 1500.0;
        h.painted_text = Some(Vec::new());
        h.session().lock().selected_layers.clear();
        for _ in 0..3 {
            h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        }
        let (cols, at) = tl.last_cols.clone().unwrap();
        let names = at.x + cols.x(Column::Name)..at.x + cols.right(Column::Name);
        let mut rows: Vec<(f32, String)> = (h.painted_text.iter().flatten())
            .filter(|(_, r)| r.center().y > at.y && names.contains(&(r.left() + 1.0)))
            .map(|(t, r)| (r.center().y, t.clone()))
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rows = rows.into_iter().map(|(_, t)| t).collect();
        Self { h, tl, rows }
    }

    fn y(&self, row: &str) -> f32 {
        let i = if row == BELOW {
            self.rows.len() + 1
        } else {
            let found = self.rows.iter().position(|r| r.contains(row));
            found.unwrap_or_else(|| panic!("no {row} in {:?}", self.rows))
        };
        self.tl.last_cols.as_ref().unwrap().1.y + (i as f32 + 0.5) * ROW_H
    }

    /// A bit of everything.
    fn select(&self) {
        let (h, layer) = (&self.h, &self.h.layer);
        let s = h.session();
        let mut s = s.lock();
        s.deselect_all();
        s.selected_layers = vec![layer.clone()];
        s.selected_props = vec![(layer.clone(), POS.to_owned())];
        s.selected_keys = vec![h.key(POS, 3.0)];
        s.selected_groups = vec![format!("{layer}#transform")];
        s.selected_items = vec![h.comp.clone()];
    }

    fn selected(&self) -> [usize; 5] {
        let s = self.h.session();
        let s = s.lock();
        [
            s.selected_layers.len(),
            s.selected_props.len(),
            s.selected_keys.len(),
            s.selected_groups.len(),
            s.selected_items.len(),
        ]
    }

    fn x(&self, column: Column, from_left: f32) -> f32 {
        let (cols, at) = self.tl.last_cols.as_ref().unwrap();
        at.x + cols.x(column) + from_left
    }

    /// `from_right` of the column's end.
    fn end(&self, column: Column, from_right: f32) -> f32 {
        let (cols, at) = self.tl.last_cols.as_ref().unwrap();
        at.x + cols.right(column) - from_right
    }
}

/// The empty places After Effects has in each row, by what they are.
fn places(s: &Scene) -> Vec<(&'static str, &'static str, f32)> {
    let cell = |i: f32| s.x(Column::Av, SW * (i + 0.5));
    let (before, inside, after) = (x_of(&s.tl, 0.8), x_of(&s.tl, 4.0), x_of(&s.tl, 8.5));
    let label = s.x(Column::Label, 8.0);
    let number = s.x(Column::Index, 12.0);
    let switches = s.end(Column::Switches, 5.0);
    let modes = s.x(Column::Modes, 100.0);
    let whip = s.x(Column::Parent, 13.0);
    let parent = s.x(Column::Parent, 60.0);
    let last = s.end(Column::Parent, -8.0);
    let mut out = Vec::new();
    // Nothing of a property's or a group's row is left of its name but the key
    // arrows of one with keyframes, and nothing right of its value.
    for row in [
        "Anchor Point",
        "Scale",
        "Rotation",
        "Transform",
        "Masks",
        "Effects",
        "Expression",
    ] {
        for (what, x) in [
            ("the eye's column", cell(0.0)),
            ("the lock's column", cell(3.0)),
            ("the label's column", label),
            ("the number's column", number),
        ] {
            out.push((row, what, x));
        }
    }
    for row in [
        "Anchor Point",
        "Position",
        "Scale",
        "Rotation",
        "Transform",
        "Masks",
        "Mask 1",
        "Effects",
        "Tint",
        "Expression",
    ] {
        let after_name = [
            ("behind the switches", switches),
            ("the modes' column", modes),
            ("the parent's column, left", whip),
            ("the parent's column", parent),
            ("the end of the outline", last),
        ];
        // (The mask's Mode and Inverted are wider than the switches.)
        out.extend(
            after_name
                .into_iter()
                .skip(usize::from(row == "Mask 1"))
                .map(|(what, x)| (row, what, x)),
        );
        if row != "Expression" {
            for (what, x) in [
                ("the graph, left", before),
                ("the graph", inside),
                ("the graph, right", after),
            ] {
                out.push((row, what, x));
            }
        }
    }
    for row in [BASE, OTHER] {
        for (what, x) in [
            ("no speaker", cell(1.0)),
            ("behind the switches", switches),
            ("the end of the outline", last),
            ("before the bar", before),
            ("after the bar", after),
        ] {
            out.push((row, what, x));
        }
    }
    for (what, x) in [
        ("left", 3.0),
        ("the names", s.x(Column::Name, 40.0)),
        ("the switches", s.x(Column::Switches, 40.0)),
        ("the parents", parent),
        ("the end of the outline", last),
        ("the graph, left", before),
        ("the graph", inside),
    ] {
        out.push((BELOW, what, x));
    }
    out
}

/// A click on any of them deselects everything but the Project panel's items,
/// and changes nothing in the project: there is no step to undo.
#[test]
fn a_click_on_an_empty_place_deselects_everything() {
    let mut s = Scene::new();
    let mut wrong = Vec::new();
    for (row, what, x) in places(&s) {
        // The middle of the row and near both of its edges: nothing of the rows
        // beside it is hit there.
        for dy in [0.0, 2.5 - ROW_H / 2.0, ROW_H / 2.0 - 2.5] {
            s.select();
            let at = pos2(x, s.y(row) + dy);
            let r = s.h.click(&mut s.tl, at, Modifiers::NONE);
            s.h.frame(&mut s.tl, Vec::new(), Modifiers::NONE);
            if s.selected() != [0, 0, 0, 0, 1] || !r.invocations.is_empty() {
                wrong.push(format!(
                    "{row}, {what} ({dy}): {:?} {:?}",
                    s.selected(),
                    r.invocations
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} are not empty:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Beside and between the controls there is nothing empty: a click a little off
/// one of them is not a click that deselects.
#[test]
fn a_click_just_beside_a_control_deselects_nothing() {
    let mut s = Scene::new();
    let name = Column::Name;
    // A property's switches begin two steps in.
    let property = s.x(name, 28.0);
    let spans = [
        (BASE, s.end(Column::Av, 0.0), s.x(name, 0.0)),
        (BASE, s.x(name, 20.0), s.end(name, 3.0)),
        (
            BASE,
            s.x(Column::Switches, 2.5),
            s.x(Column::Switches, 17.0),
        ),
        (BASE, s.x(Column::Parent, 5.0), s.end(Column::Parent, 5.0)),
        ("Position", property - 17.0, s.end(name, 3.0)),
        ("Scale", property - 1.0, s.end(name, 3.0)),
        ("Transform", s.x(name, 12.0), s.end(name, 3.0)),
        (
            "Expression",
            s.x(Column::Switches, 0.5),
            s.x(Column::Switches, 49.0),
        ),
    ];
    let open = s.tl.expanded.clone();
    let mut wrong = Vec::new();
    for (row, from, to) in spans {
        for dy in [0.0, 1.5 - ROW_H / 2.0, ROW_H / 2.0 - 1.5] {
            let mut x = from;
            while x < to {
                s.select();
                let at = pos2(x, s.y(row) + dy);
                s.h.click(&mut s.tl, at, Modifiers::NONE);
                // (A menu it opened would take the next click, an arrow moves the rows.)
                egui::Popup::close_all(&s.h.ctx);
                s.tl.expanded.clone_from(&open);
                s.h.frame(&mut s.tl, Vec::new(), Modifiers::NONE);
                if s.selected()[0] == 0 {
                    let from_name = x - s.x(name, 0.0);
                    wrong.push(format!("{row} at {from_name} from the names ({dy})"));
                }
                x += 2.0;
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "deselected {} times:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
