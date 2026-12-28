use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::Envelope;

/// A payload holding one field of each way serde reads and writes one.
#[derive(Debug, Default, Serialize, Deserialize, schemars::JsonSchema)]
struct Told {
    /// Always written, and read as the default where it is missing.
    #[serde(default)]
    listed: Vec<String>,
    /// Always written, as null where there is none.
    newest: Option<String>,
    /// Left out where there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    /// Always written, and withheld from anything printed.
    #[serde(default)]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    key: String,
}

/// What the envelope's shape says of the payload it holds, at `pointer` beneath it.
fn said(pointer: &str) -> Value {
    Envelope::<Told>::sent()
        .to_value()
        .pointer(&format!("/$defs/Told{pointer}"))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_field_always_sent_is_required_and_one_sometimes_left_out_is_not() {
    let mut required: Vec<String> = serde_json::from_value(said("/required")).unwrap_or_default();
    required.sort();

    assert_eq!(required, ["key", "listed", "newest"]);
}

#[test]
fn what_is_required_is_what_an_empty_payload_is_written_with() {
    let written = serde_json::to_value(Told::default()).unwrap_or_default();
    let mut fields: Vec<&String> = written
        .as_object()
        .into_iter()
        .flat_map(|one| one.keys())
        .collect();
    fields.sort();
    let mut required: Vec<String> = serde_json::from_value(said("/required")).unwrap_or_default();
    required.sort();

    assert_eq!(fields, required.iter().collect::<Vec<_>>());
}

#[test]
fn a_secret_keeps_its_mark() {
    let mark = format!(
        "/properties/key/{}",
        lemonfiber_error::withheld::SECRET_MARK
    );

    assert_eq!(said(&mark), json!(true));
}
