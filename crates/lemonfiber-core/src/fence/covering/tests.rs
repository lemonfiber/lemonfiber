use std::collections::BTreeSet;

use super::{Covered, Looked};
use crate::ports::docker::{Led, Lying};

/// `paths`, as a service has something mounted at each.
fn mounted(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|&path| path.to_owned()).collect()
}

/// An image asked about `asked`, declaring `volumes` and leading each path of `led` elsewhere.
fn looked(asked: &[&str], volumes: &[&str], led: &[(&str, &str)]) -> Looked {
    Looked::at(
        mounted(asked),
        Lying {
            volumes: volumes.iter().map(|&path| path.to_owned()).collect(),
            led: led
                .iter()
                .map(|&(path, to)| Led {
                    path: path.to_owned(),
                    to: to.to_owned(),
                })
                .collect(),
        },
    )
}

#[test]
fn a_link_over_the_waiting_program_is_found_and_one_leading_elsewhere_is_not() {
    for (path, to, covers) in [
        ("/config", "/lemonfiber", true),
        ("/config", "/lemonfiber/fence", true),
        ("/config", "/", true),
        ("/config", "/lemonfiber-data", false),
        ("/config", "/srv/config", false),
        ("/kept", "/lemonfiber", true),
        ("/lemonfiber", "/srv", true),
        ("/another", "/lemonfiber", false),
    ] {
        let looked = looked(&["/config", "/another"], &["/kept"], &[(path, to)]);
        let found = looked.covering(&mounted(&["/config"]));
        assert_eq!(found.is_some(), covers, "{path} leads to {to}");
    }
}

#[test]
fn an_image_answers_only_for_the_paths_it_was_asked_about() {
    let looked = looked(&["/config", "/data"], &[], &[]);

    assert!(looked.answers(&mounted(&["/config"])));
    assert!(!looked.answers(&mounted(&["/config", "/downloads"])));
    assert!(looked.covering(&mounted(&["/config"])).is_none());
}

#[test]
fn a_covered_program_is_said_with_what_was_not_touched_and_how_the_image_goes() {
    let covered = |plugin: Option<&str>| Covered {
        plugin: plugin.map(str::to_owned),
        path: "/config".to_owned(),
        to: "/lemonfiber".to_owned(),
    };
    let why = covered(Some("theirs")).why("client");

    for said in [
        "client was not started: its image leads /config",
        "Nothing else was stopped, and no setting allows it",
        "lemonfiber plugin remove theirs",
    ] {
        assert!(why.contains(said), "{why}");
    }
    assert!(covered(None)
        .why("client")
        .contains("lemonfiber update self"));
}
