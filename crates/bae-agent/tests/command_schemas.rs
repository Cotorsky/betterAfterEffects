//! What agents read about the parameters of the commands and tools: a release build has it
//! as text (`crates/bae-model/command-schemas.txt`), a debug build from the types. Both have
//! to say the same, to the letter.

use std::collections::BTreeMap;
use std::sync::Arc;

use bae_model::{CommandRegistry, DynCommand};
use serde_json::Value;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../bae-model/command-schemas.txt"
);

/// Every command of BAE.
fn commands() -> CommandRegistry {
    let mut more = CommandRegistry::new();
    bae_interop_ae::register_commands(&mut more, Arc::new(|_| None)).unwrap();
    bae_interop_ai::register_commands(&mut more).unwrap();
    more.register(bae_script::RunScript::standalone(Arc::default()))
        .unwrap();
    let ids: Vec<String> = more.infos().map(|info| info.id.clone()).collect();
    let more = ids.iter().filter_map(|id| more.get(id).cloned());
    let all: Vec<Arc<dyn DynCommand>> = bae_motion::commands()
        .into_iter()
        .chain(bae_motion::effect::effect_commands(Arc::default()))
        .chain(more)
        .collect();
    bae_agent::agent_registry(all)
}

#[test]
fn the_text_says_what_the_types_say() {
    // A release build has only the text.
    if !cfg!(debug_assertions) {
        return;
    }
    let mut want: BTreeMap<String, String> = BTreeMap::new();
    for tool in bae_agent::tools::builtin_tools() {
        let schema = Value::Object((*tool.input_schema).clone());
        want.insert(tool.id, schema.to_string());
    }
    for info in commands().infos() {
        let twice = want.insert(info.id.clone(), info.params_schema.to_string());
        assert_eq!(twice, None, "{} is a command and a tool", info.id);
    }
    // What a release build reads is what it says, letter for letter.
    for (id, schema) in &want {
        let read: Value = serde_json::from_str(schema).unwrap();
        assert_eq!(&read.to_string(), schema, "{id}");
    }

    if std::env::var_os("BAE_WRITE_SCHEMAS").is_some() {
        let text: String = want.iter().map(|(id, s)| format!("{id}\t{s}\n")).collect();
        std::fs::write(FILE, text).unwrap();
        return;
    }
    let text = std::fs::read_to_string(FILE).unwrap();
    let have: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('\t')).collect();
    let changed: Vec<&str> = want
        .iter()
        .filter(|(id, schema)| have.get(id.as_str()) != Some(&schema.as_str()))
        .map(|(id, _)| id.as_str())
        .chain(have.keys().copied().filter(|&id| !want.contains_key(id)))
        .collect();
    let sorted = text.lines().map(|l| l.split('\t').next()).is_sorted();
    assert!(
        changed.is_empty() && sorted && have.len() == text.lines().count(),
        "crates/bae-model/command-schemas.txt does not say what these commands take: \
         {changed:?}.\nRun this and commit the file:\n\n    cargo xtask schemas\n"
    );
}
