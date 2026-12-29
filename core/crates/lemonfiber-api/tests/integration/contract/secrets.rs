//! Every property whose value is a secret carries the mark an SDK hides it by.

use serde_json::Value;

use lemonfiber_error::withheld::SECRET_MARK;

/// Each definition and body holding a secret, with the property that holds it.
const HELD: [(&str, &str); 24] = [
    ("defs/Admitted.json", "/properties/token"),
    ("defs/MintedKey.json", "/properties/secret"),
    ("defs/GrantReport.json", "/properties/token"),
    ("defs/TunedReport.json", "/properties/direct"),
    ("defs/TunedReport.json", "/properties/transcoded"),
    ("defs/PlayReport.json", "/properties/stream_from"),
    ("defs/SignInCode.json", "/properties/code"),
    ("defs/SignInCode.json", "/properties/waiting"),
    ("defs/KeyClaim.json", "/properties/link"),
    ("defs/Indexer.json", "/properties/key"),
    ("defs/Provider.json", "/properties/pass"),
    ("defs/SetupGuarded.json", "/properties/secrets"),
    ("defs/Invitation.json", "/properties/join"),
    ("defs/Invitation.json", "/properties/decline"),
    ("defs/Invitation.json", "/properties/link"),
    ("defs/Invitation.json", "/properties/code"),
    ("bodies/session.json", "/properties/password"),
    ("bodies/session.json", "/properties/claim"),
    ("bodies/session-code.json", "/properties/waiting"),
    ("bodies/keys.json", "/properties/password"),
    ("bodies/keys-claim.json", "/properties/claim"),
    ("bodies/device-keys.json", "/properties/password"),
    ("bodies/device-keys-metadata.json", "/properties/password"),
    ("bodies/push-endpoints.json", "/properties/auth"),
];

/// Each action whose argument holds a secret, with the argument.
const TAKEN: [(&str, &str); 8] = [
    ("actions/settings-secret.json", "value"),
    ("actions/companion-certificate.json", "password"),
    ("actions/plugin-install.json", "inputs"),
    ("actions/config-set.json", "value"),
    ("actions/play.json", "pass"),
    ("actions/device-approve.json", "code"),
    ("actions/plugin-run.json", "inputs"),
    ("actions/plugin-update.json", "inputs"),
];

/// The schema at `at` in the file at `path`: a pointer into a definition or a body, or
/// an action's argument by its name.
fn held(files: &lemonfiber_api::contract::layout::Files, path: &str, at: &str) -> Value {
    let file: Value = files
        .get(path)
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    if at.starts_with('/') {
        return file.pointer(at).cloned().unwrap_or_default();
    }
    file.get("arguments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|argument| argument.get("name").and_then(Value::as_str) == Some(at))
        .and_then(|argument| argument.get("type"))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn every_property_holding_a_secret_is_marked_as_one() {
    let files = super::fresh();
    let unmarked: Vec<String> = HELD
        .iter()
        .chain(TAKEN.iter())
        .filter(|(path, at)| held(&files, path, at).get(SECRET_MARK) != Some(&Value::Bool(true)))
        .map(|(path, at)| format!("{path} {at}"))
        .collect();

    assert!(unmarked.is_empty(), "not marked secret: {unmarked:?}");
}

#[test]
fn the_address_an_invitation_is_declined_at_is_marked_as_going_away() {
    let files = super::fresh();
    let decline = held(&files, "defs/Invitation.json", "/properties/decline");
    let link = held(&files, "defs/Invitation.json", "/properties/link");

    assert_eq!(decline.get("deprecated"), Some(&Value::Bool(true)));
    assert_eq!(link.get("deprecated"), None);
}

#[test]
fn a_property_holding_no_secret_is_not_marked() {
    let files = super::fresh();
    let session = held(&files, "bodies/session.json", "/properties/name");
    let device = held(&files, "actions/play.json", "device");

    assert!(session.is_object(), "{session}");
    assert!(device.is_object(), "{device}");
    assert_eq!(session.get(SECRET_MARK), None);
    assert_eq!(device.get(SECRET_MARK), None);
}
