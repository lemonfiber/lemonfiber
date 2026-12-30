use super::super::named;
use crate::actions::{Arguments, Refused};

/// A change to an announce filter names the filter and the revision it was read at, both or
/// neither on a save, so none is made to a filter read before somebody else changed it.
#[test]
fn a_change_to_an_announce_filter_names_the_filter_and_the_revision_it_was_read_at() {
    let missing = |action: &str, argument: &str| {
        Err(Refused::Missing {
            action: action.to_owned(),
            argument: argument.to_owned(),
        })
    };
    let asked = |id: Option<&str>, revision: Option<&str>| Arguments {
        id: id.map(str::to_owned),
        revision: revision.map(str::to_owned),
        ..Arguments::default()
    };
    let saved = |id, revision| Arguments {
        announce_filter: Arguments::naming_everything().announce_filter,
        ..asked(id, revision)
    };
    let save = "announce-filter-save";
    assert_eq!(
        named(save, asked(None, None)),
        missing(save, "announce_filter")
    );
    assert_eq!(named(save, saved(None, Some("1"))), missing(save, "id"));
    assert_eq!(
        named(save, saved(Some("a"), None)),
        missing(save, "revision")
    );
    assert!(named(save, saved(None, None)).is_ok());
    for action in ["announce-filter-switch", "announce-filter-remove"] {
        assert_eq!(named(action, asked(None, Some("1"))), missing(action, "id"));
        assert_eq!(
            named(action, asked(Some("a"), None)),
            missing(action, "revision")
        );
    }
    let switch = "announce-filter-switch";
    assert_eq!(
        named(switch, asked(Some("a"), Some("1"))),
        missing(switch, "enabled")
    );
}
