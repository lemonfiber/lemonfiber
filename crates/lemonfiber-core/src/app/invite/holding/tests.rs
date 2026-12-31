use super::{age, asked, exactly, libraries, unrated, Opens};
use crate::ports::service::{Access, Allowed, Certificate, Unrated};

fn certificates() -> Vec<Certificate> {
    [("U", 0), ("12A", 12), ("15", 15)]
        .into_iter()
        .map(|(name, age)| Certificate {
            name: name.to_owned(),
            age,
        })
        .collect()
}

fn opening(ids: &[&str]) -> Option<Vec<String>> {
    Some(ids.iter().map(|id| (*id).to_owned()).collect())
}

/// An age limit opens more where the server names a certificate the one asked for would hold
/// back, or names none at all. No limit is always more, and a lower one never is.
#[test]
fn an_age_stands_where_it_admits_no_certificate_more() {
    let named = certificates();
    for (held, wanted, table, opens) in [
        (None, None, Some(&named), Opens::AsMuch),
        (Some(7), None, Some(&named), Opens::AsMuch),
        (Some(12), Some(12), None, Opens::AsMuch),
        (Some(12), Some(14), Some(&named), Opens::AsMuch),
        (Some(14), Some(12), Some(&named), Opens::AsMuch),
        (Some(11), Some(10), Some(&named), Opens::AsMuch),
        (Some(15), Some(12), Some(&named), Opens::More),
        (Some(11), Some(12), Some(&named), Opens::Less),
        (Some(6), Some(10), None, Opens::Less),
        (None, Some(18), Some(&named), Opens::More),
        (None, Some(12), None, Opens::More),
        (Some(15), Some(12), None, Opens::NotKnown),
        (Some(15), Some(12), Some(&Vec::new()), Opens::NotKnown),
    ] {
        assert_eq!(
            age(held, wanted, table.map(Vec::as_slice)),
            opens,
            "{held:?} for {wanted:?}"
        );
    }
}

/// One library more than was named is more, and so is every library. One fewer is less.
#[test]
fn a_library_nobody_named_is_more() {
    let held = |every_library, ids: &[&str]| Access {
        every_library,
        libraries: opening(ids).unwrap_or_default(),
        ..Access::default()
    };
    let named = |ids: &[&str]| Allowed {
        libraries: opening(ids),
        ..Allowed::default()
    };
    for (held, wanted, opens) in [
        (held(true, &[]), named(&["a", "b"]), Opens::More),
        (held(false, &["b", "a"]), named(&["a", "b"]), Opens::AsMuch),
        (held(false, &["a", "c"]), named(&["a", "b"]), Opens::More),
        (held(false, &["a"]), named(&["a", "b"]), Opens::Less),
        (held(true, &[]), Allowed::default(), Opens::AsMuch),
    ] {
        assert_eq!(libraries(&held, &wanted), opens, "{wanted:?}");
    }
}

/// Where the server names no certificates, the age asked for and a lower one are known to open no
/// more. Only a higher one is not known.
#[test]
fn without_certificates_only_a_higher_age_is_not_known() {
    for table in [None, Some([].as_slice())] {
        assert_eq!(age(Some(12), Some(12), table), Opens::AsMuch);
        assert_eq!(age(Some(6), Some(12), table), Opens::Less);
        assert_eq!(age(Some(15), Some(12), table), Opens::NotKnown);
    }
}

/// Content with no rating let through is more than having it held back.
#[test]
fn unrated_content_let_through_is_more() {
    let (back, through) = (Unrated::HeldBack, Unrated::LetThrough);
    for (held, wanted, opens) in [
        (through, Some(back), Opens::More),
        (back, Some(through), Opens::Less),
        (back, Some(back), Opens::AsMuch),
        (through, None, Opens::AsMuch),
    ] {
        assert_eq!(unrated(held, wanted), opens, "{held:?} for {wanted:?}");
    }
}

/// What was not mentioned stays as it was in what is asked for.
#[test]
fn what_nobody_mentioned_stays_in_what_is_asked_for() {
    let before = Access {
        every_library: true,
        age_limit: Some(15),
        disabled: true,
        ..Access::default()
    };
    let unchanged = asked(&before, &Allowed::default());
    assert_eq!(unchanged, before);

    let narrowed = asked(
        &before,
        &Allowed {
            libraries: opening(&["a"]),
            age_limit: Some(12),
            unrated: Some(Unrated::HeldBack),
        },
    );
    assert!(!narrowed.every_library && narrowed.disabled);
    assert_eq!(narrowed.age_limit, Some(12));
    assert_eq!(narrowed.unrated, Unrated::HeldBack);
}

/// A limit that only comes to the same is not the one asked for to the letter, so it is written
/// once more.
#[test]
fn to_the_letter_is_every_part_as_it_was_asked() {
    let held = Access {
        every_library: true,
        age_limit: Some(12),
        unrated: Unrated::HeldBack,
        ..Access::default()
    };
    let wanted = |age_limit, unrated| Allowed {
        libraries: None,
        age_limit,
        unrated,
    };
    assert!(exactly(&held, &wanted(Some(12), Some(Unrated::HeldBack))));
    assert!(!exactly(&held, &wanted(Some(14), None)));
    assert!(!exactly(&held, &wanted(None, Some(Unrated::LetThrough))));
}
