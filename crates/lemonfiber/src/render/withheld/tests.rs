use lemonfiber_core::app::restore::{Differs, Outcome, ReturnKind, Returned, Returning, Was};

use super::returning;

/// A row of `kind` with `outcome`, naming one thing of each fate.
fn row(kind: ReturnKind, outcome: Outcome) -> Returning {
    let named = |name: &str, was| Returned {
        name: name.to_owned(),
        was,
    };
    Returning {
        kind,
        differs: Differs::Yes,
        outcome,
        names: vec![named("one", Was::Removed), named("two", Was::Changed)],
        count: None,
        why: None,
    }
}

#[test]
fn a_backup_in_which_nothing_differs_says_nothing() {
    assert_eq!(returning(&[], "1 May").text(), "");
}

#[test]
fn each_kind_says_whether_it_stays_out_or_comes_back() {
    for (kind, outcome, said) in [
        (
            ReturnKind::OperatorPassword,
            Outcome::StaysOut,
            "of today stays",
        ),
        (ReturnKind::Permissions, Outcome::StaysOut, "stays away"),
        (ReturnKind::ApiKeys, Outcome::StaysOut, "stay revoked"),
        (ReturnKind::Invitations, Outcome::StaysOut, "stay withdrawn"),
        (
            ReturnKind::PushEndpoints,
            Outcome::StaysOut,
            "does not return",
        ),
        (ReturnKind::Receivers, Outcome::StaysOut, "stays away"),
        (
            ReturnKind::Credentials,
            Outcome::ComesBack,
            "They come back",
        ),
        (ReturnKind::Exposure, Outcome::ComesBack, "opens again"),
        (
            ReturnKind::Certificate,
            Outcome::ComesBack,
            "that key counts again",
        ),
    ] {
        let text = returning(&[row(kind, outcome)], "1 May").text();
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(line.contains(said), "{kind:?}: {line}");
        assert!(line.contains("backup of 1 May"), "{line}");
        assert!(
            line.contains("one (removed since), two (changed since)"),
            "{line}"
        );
    }
}

#[test]
fn what_has_no_name_is_counted_and_what_cannot_be_told_says_why() {
    let counted = Returning {
        names: Vec::new(),
        count: Some(3),
        ..row(ReturnKind::Invitations, Outcome::StaysOut)
    };
    let untold = Returning {
        differs: Differs::Untold,
        names: vec![Returned {
            name: "KEY@charts".to_owned(),
            was: Was::Untold,
        }],
        why: Some("there is no record".to_owned()),
        ..row(ReturnKind::Permissions, Outcome::ComesBack)
    };
    let bare = Returning {
        names: Vec::new(),
        ..row(ReturnKind::OperatorPassword, Outcome::StaysOut)
    };

    let text = returning(&[counted, untold, bare], "1 May").text();
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");

    assert!(line.contains("Invitations (3)."), "{line}");
    assert!(line.contains("reach: KEY@charts. Whether"), "{line}");
    assert!(
        line.contains("backup has it: there is no record."),
        "{line}"
    );
    assert!(
        line.contains("Your password for lemonfiber. The one"),
        "{line}"
    );
}
