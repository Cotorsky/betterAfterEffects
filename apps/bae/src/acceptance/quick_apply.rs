//! Edit ▸ Quick Apply in the whole interface: the keys that open it, what they leave alone, and the
//! keys effects have of their own.

use egui::{Key, Modifiers};

use super::*;

/// Control and Space: the same keys on both systems.
const CONTROL: Modifiers = Modifiers {
    ctrl: true,
    command: !cfg!(target_os = "macos"),
    ..Modifiers::NONE
};
const BLUR: &str = "ADBE Gaussian Blur 2";

fn is_open(h: &Ui) -> bool {
    use bae_ui::DialogHost as _;
    let resources = h.state().app.resources();
    let quick = resources.get::<std::sync::Arc<bae_ui_motion::QuickApply>>();
    quick.expect("it is registered").is_open(resources)
}

/// How many effects each layer has, from the top.
fn effects(h: &Ui) -> Vec<Vec<String>> {
    let stage = h.state().stage();
    let name = |e: &PrimPath| {
        let value = bae_motion::query::static_value(&stage.prim(e)?, "match_name")?;
        value.as_str().map(str::to_owned)
    };
    let of = |l: &PrimPath| {
        let all = bae_motion::effect::effects_of(stage, l);
        all.iter().filter_map(name).collect()
    };
    h.state().layers().iter().map(of).collect()
}

fn select_all(h: &mut Ui) {
    let layers = h.state().layers();
    h.state().session().lock().selected_layers = layers;
    settle(h);
}

#[test]
fn both_keys_open_it_and_one_undo_takes_back_what_enter_did() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect", "shape:ellipse"]);
    let blurred = vec![vec![BLUR.to_owned()]; 2];
    for (modifiers, open) in [(CONTROL, Key::Space), (Modifiers::COMMAND, Key::Enter)] {
        select_all(&mut h);
        key(&mut h, modifiers, open);
        assert!(is_open(&h), "{open:?} opened nothing");
        assert!(!h.state().is_playing(), "Space played");
        type_text(&mut h, "gsmh");
        key(&mut h, Modifiers::NONE, Key::Enter);
        assert!(!is_open(&h));
        assert_eq!(effects(&h), blurred);
        let (m, k) = cmd(Key::Z);
        key(&mut h, m, k);
        assert_eq!(effects(&h), vec![Vec::<String>::new(); 2]);
    }
    // Space alone still plays.
    key(&mut h, Modifiers::NONE, Key::Space);
    assert!(!is_open(&h) && h.state().is_playing());
}

/// The key its settings give it is the one the shortcut editor has.
#[test]
fn its_key_can_be_another_one() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect"]);
    let params = serde_json::json!({
        "action": bae_ui_motion::QUICK_APPLY,
        "params": {"console": true},
        "key": "Shift+Tab",
    });
    let bind = bae_ui::action::ids::BIND_KEY;
    h.state_mut()
        .dispatch(Invocation::with_params(bind, params));
    settle(&mut h);
    key(&mut h, CONTROL, Key::Space);
    assert!(!is_open(&h));
    key(&mut h, Modifiers::SHIFT, Key::Tab);
    assert!(is_open(&h));
    key(&mut h, Modifiers::NONE, Key::Escape);
    // AE's own stays.
    key(&mut h, Modifiers::COMMAND, Key::Enter);
    assert!(is_open(&h));
}

/// A text field keeps Ctrl+Space for itself (an input method, an expression's words), and keys
/// that are lent open it for as long as they are.
#[test]
fn keys_that_are_lent_open_it_and_a_text_field_keeps_its_own() {
    let mut h = gui();
    comp_with(&mut h, &["shape:rect"]);
    let lend = |h: &mut Ui, with: &[&str], without: &[&str]| {
        let chord = |c: &&str| bae_ui::Chord::parse(c).unwrap();
        let keys = bae_ui::LentKeys {
            action: bae_ui_motion::QUICK_APPLY.to_owned(),
            params: serde_json::json!({"console": true}),
            with: with.iter().map(chord).collect(),
            without: without.iter().map(chord).collect(),
        };
        h.state_mut().workspace.workbench().lend_keys(keys);
    };
    // What FX Console was changed to opens it in place of what it did.
    lend(&mut h, &["Shift+Space"], &[]);
    key(&mut h, Modifiers::SHIFT, Key::Space);
    assert!(is_open(&h) && !h.state().is_playing());
    // In its field the letters go on.
    key(&mut h, CONTROL, Key::Space);
    assert!(is_open(&h));
    key(&mut h, Modifiers::NONE, Key::Escape);
    // Left to the other program's window: nothing opens here.
    lend(&mut h, &[], &["Ctrl+Space"]);
    key(&mut h, CONTROL, Key::Space);
    assert!(!is_open(&h));
    key(&mut h, Modifiers::COMMAND, Key::Enter);
    assert!(is_open(&h));
    key(&mut h, Modifiers::NONE, Key::Escape);
    lend(&mut h, &[], &[]);
    key(&mut h, CONTROL, Key::Space);
    assert!(is_open(&h));
}
