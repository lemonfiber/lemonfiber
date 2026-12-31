use super::{declared, declared_minor, speaks, spoken_at, Declared};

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
    assert_eq!(media.map(|capability| capability.highest_minor()), Some(11));
}

#[test]
fn the_highest_minor_of_a_major_counts_the_fields_its_operations_gained() {
    let highest = |name: &str| {
        super::capabilities::all()
            .into_iter()
            .find(|capability| capability.name == name)
            .map(|capability| capability.highest_minor())
    };
    assert_eq!(highest("books.curate"), Some(3));
    assert_eq!(highest("identity.source"), Some(4));
    assert_eq!(highest("invite.decline"), Some(3));
    assert_eq!(highest("request.intake"), Some(4));
    assert_eq!(highest("stream.guard"), Some(1));
    assert_eq!(highest("music.curate"), Some(3));
    assert_eq!(highest("subtitles.fetch"), Some(3));
    assert_eq!(highest("library.curate"), Some(11));
    assert_eq!(highest("download.torrent"), Some(2));
    assert_eq!(highest("download.usenet"), Some(2));
}

#[test]
fn a_field_carries_the_minor_it_was_added_at_on_its_own_schema() {
    let lookup = super::capabilities::all()
        .into_iter()
        .find(|capability| capability.name == "books.curate")
        .and_then(|capability| {
            capability
                .operations
                .into_iter()
                .find(|operation| operation.name == "lookup")
        });
    let since = |field: &str| {
        lookup.as_ref().and_then(|operation| {
            operation
                .answered
                .as_value()
                .pointer(&format!(
                    "/$defs/Candidate/properties/{field}/x-lemonfiber-since"
                ))
                .and_then(serde_json::Value::as_u64)
        })
    };
    assert_eq!(since("approximate"), Some(2));
    assert_eq!(since("name"), None);
}

/// The door's envelope holds the media server's declaration, so both contracts carry the field.
#[test]
fn a_field_two_contracts_carry_is_marked_with_the_minor_of_the_one_that_publishes_it() {
    let marks = |capability: &str, operation: &str| {
        super::capabilities::all()
            .into_iter()
            .filter(|one| one.name == capability)
            .flat_map(|one| one.operations)
            .filter(|one| one.name == operation)
            .filter_map(|one| {
                let at = "/$defs/Token/properties/fields/x-lemonfiber-since";
                one.answered.as_value().pointer(at).cloned()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(marks("media.serve", "declared"), [serde_json::json!(10)]);
    assert_eq!(marks("stream.guard", "guarding"), [serde_json::json!(1)]);
}

#[test]
fn a_contract_named_up_to_a_minor_is_read_back_at_that_minor() {
    let named = spoken_at("books.curate", 1, 2);
    assert_eq!(named, "books.curate@1.2");
    assert_eq!(declared(&named).map(|one| one.minor), Some(2));
}
