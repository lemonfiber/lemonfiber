use serde_json::json;

use super::{issued, redacted, written_out};

#[test]
fn a_string_that_is_not_empty_at_a_named_place_is_written_redacted_however_short() {
    let answer = json!({"api_key": "k", "url": "http://source:3000/api", "categories": [2000]});

    assert_eq!(
        redacted(&["/api_key"], answer),
        json!({"api_key": "<redacted>", "url": "http://source:3000/api", "categories": [2000]})
    );
}

#[test]
fn the_whole_answer_is_a_place_where_it_is_named_by_the_empty_pointer() {
    assert_eq!(redacted(&[""], json!("k3y")), json!("<redacted>"));
    assert_eq!(
        redacted(&[""], json!({"detail": "refused"})),
        json!({"detail": "refused"})
    );
}

#[test]
fn any_other_value_at_a_named_place_is_written_as_it_is() {
    let held = [
        json!({"api_key": ""}),
        json!({"api_key": null}),
        json!({"api_key": 1234}),
        json!({"api_key": ["k3y"]}),
        json!({"api_key": {"value": "k3y"}}),
        json!({"url": "http://source:3000/api"}),
    ];
    assert_eq!(held.len(), 6);

    for answer in held {
        assert_eq!(redacted(&["/api_key"], answer.clone()), answer);
    }
}

#[test]
fn a_place_no_contract_names_is_written_as_it_is_whatever_its_field_is_called() {
    let answer = json!({"api_key": "k3y", "token": "t0k3n", "password": "secret-ish"});

    assert_eq!(redacted(&[], answer.clone()), answer);
    assert_eq!(
        redacted(&["/token"], answer),
        json!({"api_key": "k3y", "token": "<redacted>", "password": "secret-ish"})
    );
}

#[test]
fn what_is_issued_is_each_string_at_a_named_place() {
    let answer = json!({"api_key": "k3y", "id": 7, "token": ""});

    assert_eq!(
        issued(&["/api_key", "/id", "/token", "/missing"], &answer),
        vec!["k3y".to_owned(), String::new()]
    );
}

#[test]
fn a_credential_is_written_out_only_where_a_named_place_holds_one_not_redacted() {
    let places = ["/token", "/api_key"];

    assert_eq!(
        written_out(&places, &json!({"token": "<redacted>", "api_key": "k3y"})),
        Some("/api_key")
    );
    assert_eq!(
        written_out(&places, &json!({"token": "<redacted>", "api_key": ""})),
        None
    );
    assert_eq!(
        written_out(&places, &json!({"token": 7, "api_key": null})),
        None
    );
    assert_eq!(written_out(&[], &json!({"api_key": "k3y"})), None);
}

#[test]
fn a_place_in_each_of_a_list_is_written_redacted_in_every_one_of_them() {
    let answer = json!([
        {"name": "one", "api_key": "k3y"},
        {"name": "two", "api_key": ""},
        {"name": "three", "api_key": "k3y-tw0"},
    ]);
    let places = ["/*/api_key"];
    assert_eq!(issued(&places, &answer), ["k3y", "", "k3y-tw0"]);
    assert_eq!(written_out(&places, &answer), Some("/*/api_key"));
    let written = redacted(&places, answer);
    assert_eq!(
        written,
        json!([
            {"name": "one", "api_key": "<redacted>"},
            {"name": "two", "api_key": ""},
            {"name": "three", "api_key": "<redacted>"},
        ])
    );
    assert_eq!(written_out(&places, &written), None);
    assert_eq!(
        redacted(&places, json!({"detail": "none"})),
        json!({"detail": "none"})
    );
}
