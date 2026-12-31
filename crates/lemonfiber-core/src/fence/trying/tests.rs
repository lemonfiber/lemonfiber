use std::collections::BTreeMap;

use super::{arguments, handed, read, CameTo};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|&word| word.to_owned()).collect()
}

#[test]
fn the_guards_own_start_follows_what_is_watched_for_and_no_value_is_among_them() {
    assert_eq!(
        arguments(&words(&["https://one.example"]), &words(&["/init", "run"])),
        words(&[
            "try",
            "120",
            "AUTH_FAILED",
            "https://one.example",
            "--",
            "/init",
            "run"
        ])
    );
}

#[test]
fn nobody_is_asked_where_no_address_is_named() {
    assert_eq!(
        arguments(&[], &words(&["/init"])),
        words(&["try", "120", "AUTH_FAILED", "-", "--", "/init"])
    );
}

#[test]
fn each_setting_is_handed_over_whole_and_ended() {
    let settings = BTreeMap::from([
        ("KEY".to_owned(), "a=b c".to_owned()),
        ("TYPE".to_owned(), String::new()),
    ]);
    assert_eq!(handed(&settings).bytes(), b"KEY=a=b c\0TYPE=\0");
}

#[test]
fn only_what_the_program_says_is_read() {
    let address = CameTo::Taken(Some("203.0.113.7".to_owned()));
    assert_eq!(read("taken 203.0.113.7\n"), Some(address));
    assert_eq!(read("taken\n"), Some(CameTo::Taken(None)));
    assert_eq!(read("refused\n"), Some(CameTo::Refused));
    let why = "https://one.example did not answer through the tunnel";
    assert_eq!(
        read(&format!("silent: {why}\n")),
        Some(CameTo::Silent(why.to_owned()))
    );
    for other in ["", "taken a tunnel", "taken 203.0.113.7 again", "held"] {
        assert_eq!(read(other), None, "{other}");
    }
}
