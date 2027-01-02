use serde_json::json;

use super::{is_a_host, names};

/// Whether `name`, asked with beside `others`, may be said.
fn is_said(name: &str, others: &serde_json::Value) -> bool {
    names(json!({ "name": name, "of": others }).to_string().as_bytes()).contains(name)
}

fn secret(parts: &[&str]) -> String {
    parts.concat()
}

#[test]
fn a_name_that_may_repeat_a_secret_is_left_out() {
    let hunter = secret(&["hunt", "er2"]);
    let short = secret(&["abc", "123"]);
    for (name, password) in [
        ("hunter", &hunter),
        ("Hunter", &hunter),
        ("my hunter films", &hunter),
        ("hun", &hunter),
        ("my-abc123", &short),
        ("abc%3123", &secret(&["abc", "1", "23"])),
        ("YWJjMTI0", &secret(&["abc", "124"])),
    ] {
        assert!(!is_said(name, &json!({ "password": password })), "{name}");
    }
    assert!(is_said("Films", &json!({ "password": hunter })));
}

#[test]
fn a_number_and_what_a_field_is_called_count_as_secrets_too() {
    assert!(!is_said("room 482913", &json!({ "code": 482_913 })));
    assert!(!is_said(
        "my-abc123",
        &json!({ "held": { "abc123": true } })
    ));
    assert!(is_said("nzbget 6789", &json!({ "port": 6789 })));
    assert!(!is_said("room 482913", &json!({ "pin": "482913" })));
}

#[test]
fn a_field_that_holds_no_secret_takes_no_name_away() {
    let beside = json!({
        "protocol": "nzbget",
        "category": "nzbget",
        "folder": "/data/downloads/nzbget",
        "host": "nzbget",
        "base": "/nzbget",
    });
    assert!(is_said("nzbget", &beside));
}

#[test]
fn a_host_is_said_where_it_is_a_name_or_an_address_with_a_port_at_most() {
    for host in [
        "sonarr",
        "sonarr.home:8989",
        "10.0.0.2",
        "::1",
        "[fe80::1]:80",
    ] {
        assert!(is_a_host(host), "{host}");
        assert!(names(json!({ "host": host }).to_string().as_bytes()).contains(host));
    }
    for host in [
        "me:word@sonarr",
        "http://sonarr",
        "sonarr:word",
        "sonarr/word",
        "[word]:80",
        "",
    ] {
        assert!(!is_a_host(host), "{host:?}");
        assert!(names(json!({ "host": host }).to_string().as_bytes()).is_empty());
    }
}

#[test]
fn what_stands_in_the_place_of_a_host_or_a_folder_takes_away_a_name_that_repeats_it() {
    let token = secret(&["abc", "123", "token"]);
    let key = secret(&["abcdef", "1234", "567890", "abcd"]);
    for (nth, (field, held, name)) in [
        (
            "host",
            "me:wordless@sonarr".to_owned(),
            "wordless".to_owned(),
        ),
        ("host", format!("{token}@nas"), format!("my {token} films")),
        ("host", format!("{token}@nas"), token.clone()),
        ("path", format!("http://nas/feed?k={token}"), token.clone()),
        ("folder", format!("/hooks/{key}/arrived"), key.clone()),
        ("root_folder", format!("me:{token}@nas/tv"), token.clone()),
    ]
    .into_iter()
    .enumerate()
    {
        let asked = json!({ "name": name, field: held }).to_string();
        assert!(names(asked.as_bytes()).is_empty(), "{field}, case {nth}");
    }
}

#[test]
fn a_name_with_a_login_in_it_is_left_out() {
    for name in ["token@nas", "me:token@nas", "http://nas"] {
        assert!(!is_said(name, &json!({})), "{name}");
    }
}

#[test]
fn a_folder_is_said_and_an_address_or_a_key_in_its_place_is_not() {
    let key = secret(&["abcdef", "1234", "567890", "abcd"]);
    for (nth, (folder, is_said)) in [
        ("/data/media/tv".to_owned(), true),
        ("/data/Kids & Family/tv".to_owned(), true),
        ("http://me:word@host/tv".to_owned(), false),
        ("/me:word@host/tv".to_owned(), false),
        ("/feed?word".to_owned(), false),
        (format!("/hooks/{key}"), false),
    ]
    .into_iter()
    .enumerate()
    {
        for field in ["folder", "path", "root_folder"] {
            let asked = json!({ field: folder, "sort": "tv" }).to_string();
            assert_eq!(
                names(asked.as_bytes()).contains(&folder),
                is_said,
                "{field}, case {nth}"
            );
        }
    }
}

#[test]
fn a_request_that_does_not_read_holds_no_name() {
    assert!(names(b"name").is_empty());
}
