use lemonfiber_core::model::{Going, InTheWay};
use lemonfiber_core::update::run::Barring;

use super::barring;

/// One service in the way, of a version `found` or none said for `unknown`.
fn one(name: &str, found: Option<&str>, unknown: Option<&str>) -> InTheWay {
    InTheWay {
        plugin: name.to_lowercase(),
        service: name.to_lowercase(),
        name: name.to_owned(),
        found: found.map(str::to_owned),
        unknown: unknown.map(str::to_owned),
        oldest: "12".to_owned(),
        directory: "/srv/stack/config/one".to_owned(),
        keeping: found.is_none().then(|| "start it as it is.".to_owned()),
        lost: "its accounts are lost.".to_owned(),
        kept: "Your files are not touched.".to_owned(),
        steps: vec![Going {
            said: "Take it off".to_owned(),
            command: vec![
                "lemonfiber".to_owned(),
                "plugin".to_owned(),
                "remove".to_owned(),
            ],
            moves: None,
        }],
    }
}

/// Every service in the way is said, with its data's version or why none is known, both ways
/// on, and the update again.
#[test]
fn every_service_in_the_way_is_said_with_both_ways_on() {
    let said = barring(&Barring {
        in_the_way: vec![
            one("Komga", Some("10.11.11"), None),
            one("Kavita", None, Some("Nothing says its version")),
            one("Plain", None, None),
        ],
        then: vec![
            "lemonfiber".to_owned(),
            "update".to_owned(),
            "stack".to_owned(),
        ],
    })
    .text();
    for words in [
        "Nothing was changed",
        "Komga: its data is of version 10.11.11, and the new Komga takes data from 12 on.",
        "Kavita: Nothing says its version.",
        "This version cannot take that data over.",
        "To keep its data: start it as it is.",
        "To start afresh: its accounts are lost. Your files are not touched.",
        "Take it off: `lemonfiber plugin remove`",
        "`lemonfiber update stack`",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
}
