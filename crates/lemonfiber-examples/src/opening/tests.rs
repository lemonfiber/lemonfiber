use serde_json::{json, Value};

use super::abridged;

fn setting(name: &str, variables: &[&str]) -> Value {
    let readers: Vec<Value> = variables
        .iter()
        .map(|variable| json!({ "variable": variable }))
        .collect();
    json!({ "name": name, "readers": readers })
}

#[test]
fn a_settings_read_keeps_two_that_only_open_hosts_and_every_other() {
    let read = |also: &[Value]| {
        let mut settings = vec![
            setting("core", &[]),
            setting("a:one", &["egress"]),
            setting("a:two", &["egress", "egress"]),
        ];
        settings.extend(also.iter().cloned());
        settings.push(setting("a:both", &["MODE", "egress"]));
        settings.push(setting("a:mode", &["MODE"]));
        json!({ "data": { "settings": settings } })
    };
    let mut envelope = read(&[setting("a:three", &["egress"])]);

    abridged(&mut envelope);

    assert_eq!(envelope, read(&[]));
}

#[test]
fn an_answer_listing_no_settings_is_left_as_it_was() {
    let answered = json!({ "kind": "status", "data": { "running": true } });
    let mut envelope = answered.clone();

    abridged(&mut envelope);

    assert_eq!(envelope, answered);
}
