use super::*;

#[test]
fn a_field_no_filter_can_hold_is_refused_by_its_name() {
    let ctx = machine("filters-fields");
    let held = holding(Vec::new());
    let one = |value: &str| vec![value.to_owned()];
    let mut untracked = drafted("films");
    untracked.trackers = Vec::new();
    for (draft, field) in [
        (drafted(" "), "name"),
        (drafted(&"a".repeat(101)), "name"),
        (drafted("fil\nms"), "name"),
        (untracked, "trackers"),
        (
            wanting(|wants| wants.resolutions = one("8K")),
            "wants.resolutions",
        ),
        (wanting(|wants| wants.sources = one("CAM")), "wants.sources"),
        (wanting(|wants| wants.codecs = one("mpeg")), "wants.codecs"),
        (wanting(|wants| wants.words = one("a,b")), "wants.words"),
        (wanting(|wants| wants.without = one(" ")), "wants.without"),
        (wanting(|wants| wants.titles = one("a\tb")), "wants.titles"),
        (wanting(|wants| wants.groups = one("a,b")), "wants.groups"),
        (
            wanting(|wants| wants.without_groups = one("")),
            "wants.without_groups",
        ),
        (
            wanting(|wants| wants.categories = one("a,b")),
            "wants.categories",
        ),
        (
            wanting(|wants| {
                wants.smallest = Some(2);
                wants.largest = Some(1);
            }),
            "wants.smallest",
        ),
    ] {
        assert_eq!(
            refusal(saved(&ctx, &draft, None, Some(&held))),
            Some((announce::BAD_FILTER, Some(field.to_owned())))
        );
    }
    let mut elsewhere = drafted("films");
    elsewhere.trackers = one("another");
    assert_eq!(
        refusal(saved(&ctx, &elsewhere, None, Some(&held))),
        Some((announce::NO_SUCH_TRACKER, Some("trackers".to_owned())))
    );
    let mut nowhere = drafted("films");
    nowhere.destination = "Books".to_owned();
    assert_eq!(
        refusal(saved(&ctx, &nowhere, None, Some(&held))),
        Some((
            announce::NO_SUCH_DESTINATION,
            Some("destination".to_owned())
        ))
    );
    assert_eq!(
        refusal(saved(&ctx, &drafted("films"), None, None)),
        Some((announce::WATCHER_UNANSWERED, None))
    );
    assert!(rules(&ctx).is_empty());
}

#[test]
fn a_name_or_a_text_no_surface_shows_whole_is_refused_and_names_drawn_alike_are_one() {
    let ctx = machine("filters-hidden");
    let held = holding(vec![Seen {
        drafted: drafted("by\u{200b} hand"),
        ..theirs(0)
    }]);
    for hidden in ['\u{202e}', '\u{200b}', '\u{feff}'] {
        assert_eq!(
            refusal(saved(
                &ctx,
                &drafted(&format!("fi{hidden}lms")),
                None,
                Some(&held)
            )),
            Some((announce::BAD_FILTER, Some("name".to_owned())))
        );
        let word = wanting(|wants| wants.words = vec![format!("re{hidden}mux")]);
        assert_eq!(
            refusal(saved(&ctx, &word, None, Some(&held))),
            Some((announce::BAD_FILTER, Some("wants.words".to_owned())))
        );
    }
    let taken = Some((announce::FILTER_NAME_TAKEN, Some("name".to_owned())));
    assert_eq!(
        refusal(saved(&ctx, &drafted("by hand"), None, Some(&held))),
        taken
    );
    assert!(saved(&ctx, &drafted("two words"), None, Some(&held)).is_ok());
    assert_eq!(
        refusal(saved(&ctx, &drafted("two\u{a0} words"), None, Some(&held))),
        taken
    );
}

#[test]
fn a_name_whose_letters_are_composed_another_way_is_the_same_name() {
    let ctx = machine("filters-composed");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("\u{e9}t\u{e9}"), None, Some(&held)).is_ok());
    assert_eq!(
        refusal(saved(
            &ctx,
            &drafted("e\u{301}te\u{301}"),
            None,
            Some(&held)
        )),
        Some((announce::FILTER_NAME_TAKEN, Some("name".to_owned())))
    );
}

#[test]
fn every_list_and_every_text_of_a_filter_has_an_end() {
    let ctx = machine("filters-bounded");
    let held = holding(Vec::new());
    let many = |one: &str| vec![one.to_owned(); AnnounceWants::MOST_VALUES + 1];
    let long = vec!["a".repeat(AnnounceWants::LONGEST_VALUE + 1)];
    let mut tracked = drafted("films");
    tracked.trackers = many(TRACKER);
    for (draft, field) in [
        (tracked, "trackers"),
        (wanting(|wants| wants.words = many("a")), "wants.words"),
        (wanting(|wants| wants.without = many("a")), "wants.without"),
        (wanting(|wants| wants.titles = many("a")), "wants.titles"),
        (
            wanting(|wants| wants.years = vec![2010; AnnounceWants::MOST_VALUES + 1]),
            "wants.years",
        ),
        (
            wanting(|wants| wants.resolutions = many("1080p")),
            "wants.resolutions",
        ),
        (
            wanting(|wants| wants.sources = many("WEB-DL")),
            "wants.sources",
        ),
        (wanting(|wants| wants.codecs = many("x265")), "wants.codecs"),
        (wanting(|wants| wants.groups = many("a")), "wants.groups"),
        (
            wanting(|wants| wants.without_groups = many("a")),
            "wants.without_groups",
        ),
        (
            wanting(|wants| wants.categories = many("a")),
            "wants.categories",
        ),
        (wanting(|wants| wants.titles = long.clone()), "wants.titles"),
    ] {
        assert_eq!(
            refusal(saved(&ctx, &draft, None, Some(&held))),
            Some((announce::BAD_FILTER, Some(field.to_owned())))
        );
    }
    for at in 0..200 {
        let rule = AnnounceRule {
            id: at.to_string(),
            ..crate::test_support::an_announce_rule(&format!("filter {at}"))
        };
        kept_as(&ctx, &rule);
    }
    assert_eq!(
        refusal(saved(&ctx, &drafted("films"), None, Some(&held))),
        Some((announce::BAD_FILTER, None))
    );
}

#[test]
fn a_filter_held_to_nothing_in_other_words_is_said_to_take_everything() {
    let words = |word: &str| AnnounceWants {
        words: vec![word.to_owned()],
        ..AnnounceWants::default()
    };
    for open in [
        AnnounceWants::default(),
        words("*"),
        words("**"),
        words("?*"),
        AnnounceWants {
            titles: vec!["*".to_owned()],
            smallest: Some(0),
            ..AnnounceWants::default()
        },
    ] {
        assert!(open.takes_everything(), "{open:?}");
    }
    for held in [
        words("remux*"),
        words("?"),
        AnnounceWants {
            smallest: Some(1),
            ..AnnounceWants::default()
        },
        AnnounceWants {
            without: vec!["cam".to_owned()],
            ..words("*")
        },
    ] {
        assert!(!held.takes_everything(), "{held:?}");
    }
}

#[test]
fn every_condition_is_taken_away_before_any_is_given() {
    let whole = AnnounceWants {
        words: vec!["a".to_owned()],
        without: vec!["a".to_owned()],
        titles: vec!["a".to_owned()],
        years: vec![2010],
        resolutions: vec!["a".to_owned()],
        sources: vec!["a".to_owned()],
        codecs: vec!["a".to_owned()],
        groups: vec!["a".to_owned()],
        without_groups: vec!["a".to_owned()],
        smallest: Some(1),
        largest: Some(2),
        categories: vec!["a".to_owned()],
        freeleech: true,
    };
    let cleared = Wanting {
        cleared: vec![
            Condition::Words,
            Condition::Without,
            Condition::Titles,
            Condition::Years,
            Condition::Resolutions,
            Condition::Sources,
            Condition::Codecs,
            Condition::Groups,
            Condition::WithoutGroups,
            Condition::Smallest,
            Condition::Largest,
            Condition::Categories,
            Condition::Freeleech,
        ],
        years: Some(vec![2011]),
        ..Wanting::default()
    };
    assert_eq!(
        cleared.made_to(whole),
        AnnounceWants {
            years: vec![2011],
            ..AnnounceWants::default()
        }
    );
}
