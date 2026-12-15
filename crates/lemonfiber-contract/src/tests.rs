use super::{declared, declared_minor, speaks, Declared};

#[test]
fn a_contract_named_bare_declares_minor_zero_and_one_naming_a_minor_declares_it() {
    assert_eq!(
        declared("media.serve@1"),
        Some(Declared {
            capability: "media.serve",
            major: 1,
            minor: 0,
        })
    );
    assert_eq!(
        declared("media.serve@1.9"),
        Some(Declared {
            capability: "media.serve",
            major: 1,
            minor: 9,
        })
    );
    assert_eq!(declared("media.serve@1.0").map(|one| one.minor), Some(0));
}

#[test]
fn anything_else_names_no_contract() {
    for unread in [
        "",
        "media.serve",
        "@1",
        "media.serve@",
        "media.serve@1.",
        "media.serve@.9",
        "media.serve@1.9.2",
        "media.serve@+1",
        "media.serve@1.-9",
        "media.serve@one",
        "media.serve@01",
        "media.serve@1.09",
    ] {
        assert_eq!(declared(unread), None, "{unread}");
    }
}

#[test]
fn a_speaker_is_matched_by_capability_and_major_whatever_minor_it_names() {
    let spoken = vec!["identity.source@1".to_owned(), "media.serve@1.9".to_owned()];
    assert_eq!(declared_minor(&spoken, "media.serve", 1), Some(9));
    assert_eq!(declared_minor(&spoken, "identity.source", 1), Some(0));
    assert_eq!(declared_minor(&spoken, "media.serve", 2), None);
    assert!(speaks(&spoken, "media.serve", 1));
    assert!(!speaks(&spoken, "library.curate", 1));
}

#[test]
fn the_highest_minor_of_a_major_is_its_newest_operation_or_case() {
    let media = super::capabilities::all()
        .into_iter()
        .find(|capability| capability.name == "media.serve");
    assert_eq!(media.map(|capability| capability.highest_minor()), Some(10));
}
