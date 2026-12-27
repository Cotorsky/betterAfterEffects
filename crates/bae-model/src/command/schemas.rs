//! The parameters' JSON Schemas of the commands and the agent tools as a release build has
//! them: `command-schemas.txt` of this crate, deflated by `build.rs`. A line is an ID, a tab
//! and the schema; the lines are in the order of the IDs. `cargo xtask schemas` writes the
//! file anew after the parameters of a command changed.

use std::io::Read as _;
use std::sync::OnceLock;

use serde_json::Value;

const DEFLATED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/command-schemas.bin"));

/// The schema of `id`; one that says nothing if the file has none.
pub(super) fn given(id: &str) -> Value {
    static TEXT: OnceLock<String> = OnceLock::new();
    let text = TEXT.get_or_init(|| {
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(DEFLATED)
            .read_to_string(&mut text)
            .expect("build.rs deflated it");
        text
    });
    line(text, id)
        .and_then(|schema| serde_json::from_str(schema).ok())
        .unwrap_or_else(|| serde_json::json!({ "type": "object" }))
}

/// What the line of `id` says.
fn line<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(id)?.strip_prefix('\t'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_found_by_its_whole_id() {
        let text = "key.set\t{\"a\":1}\nkey.set_at\t{\"b\":2}\r\nset\t{}\n";
        assert_eq!(line(text, "key.set"), Some("{\"a\":1}"));
        assert_eq!(line(text, "key.set_at"), Some("{\"b\":2}"));
        assert_eq!(line(text, "set"), Some("{}"));
        assert_eq!(line(text, "key"), None);
    }

    #[test]
    fn a_release_build_has_the_schemas() {
        assert!(given("prim.create")["properties"].is_object());
        assert_eq!(given("no.such"), serde_json::json!({ "type": "object" }));
    }
}
