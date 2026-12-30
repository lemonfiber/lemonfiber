use super::*;

#[test]
fn a_watcher_that_was_not_asked_leaves_switching_off_and_removing_and_nothing_it_would_check() {
    let ctx = machine("filters-unasked");
    assert!(saved(&ctx, &drafted("films"), None, Some(&holding(Vec::new()))).is_ok());
    let unanswered = Some((announce::WATCHER_UNANSWERED, None));
    let switch = |enabled| FilterAction::Switch {
        which: Which::Name("films".to_owned()),
        revision: None,
        enabled,
    };
    let amend = |name: &str| FilterAction::Amend {
        name: name.to_owned(),
        change: Box::new(FilterChange::default()),
        confirm: false,
    };
    assert_eq!(refusal(commanded(&ctx, switch(true), None)), unanswered);
    assert!(matches!(
        commanded(&ctx, switch(false), None),
        Ok(crate::model::AnnounceFiltered::Kept {
            handed_over: false,
            ..
        })
    ));
    assert_eq!(refusal(commanded(&ctx, amend("films"), None)), unanswered);
    assert_eq!(
        refusal(commanded(
            &ctx,
            removing(Which::Name("by hand".to_owned()), true),
            None
        )),
        unanswered
    );
    assert!(matches!(
        commanded(&ctx, removing(Which::Name("films".to_owned()), true), None),
        Ok(crate::model::AnnounceFiltered::Removed {
            handed_over: false,
            ..
        })
    ));
    assert!(rules(&ctx).is_empty());
}

#[test]
fn a_filter_made_by_hand_is_not_switched_through_a_command() {
    let ctx = machine("filters-theirs-commanded");
    let held = holding(vec![theirs(0)]);
    let switch = FilterAction::Switch {
        which: Which::Id("7".to_owned()),
        revision: Some("read".to_owned()),
        enabled: false,
    };
    assert_eq!(
        refusal(asked(&ctx, switch, &held)),
        Some((announce::NOT_OURS, None))
    );
}

#[test]
fn taking_a_filter_over_says_what_it_would_do_until_it_is_agreed_to() {
    use crate::model::AnnounceFiltered;
    let ctx = machine("filters-take-over-asked");
    let held = holding(vec![theirs(3)]);
    let take = |confirm| FilterAction::Save {
        drafted: Box::new(drafted("films")),
        replaces: Some(("7".to_owned(), "read".to_owned())),
        confirm,
    };
    assert!(matches!(
        asked(&ctx, take(false), &held),
        Ok(AnnounceFiltered::TakesOver { original, left_behind: 3, .. }) if original.id == "7"
    ));
    assert!(rules(&ctx).is_empty());
    assert!(matches!(
        asked(&ctx, take(true), &held),
        Ok(AnnounceFiltered::Kept { original: Some(original), .. }) if original.id == "7"
    ));
}

#[test]
fn a_filter_is_saved_changed_in_part_switched_and_removed_only_once_agreed_to() {
    use crate::model::AnnounceFiltered;
    let ctx = machine("filters-commanded");
    let held = holding(Vec::new());
    let films = || Which::Name("films".to_owned());
    let save = FilterAction::Save {
        drafted: Box::new(drafted("films")),
        replaces: None,
        confirm: false,
    };
    assert!(matches!(
        asked(&ctx, save, &held),
        Ok(AnnounceFiltered::Kept {
            revision: Some(_),
            takes_everything: true,
            ..
        })
    ));
    let amend = FilterAction::Amend {
        name: "films".to_owned(),
        change: Box::new(FilterChange {
            wants: Wanting {
                freeleech: Some(true),
                ..Wanting::default()
            },
            ..FilterChange::default()
        }),
        confirm: true,
    };
    assert!(matches!(
        asked(&ctx, amend, &held),
        Ok(AnnounceFiltered::Kept {
            takes_everything: false,
            ..
        })
    ));
    let switch = FilterAction::Switch {
        which: films(),
        revision: None,
        enabled: false,
    };
    assert!(asked(&ctx, switch, &held).is_ok());
    assert!(rules(&ctx)
        .iter()
        .all(|rule| !rule.enabled && rule.wants.freeleech && rule.cap.grabs == 5));
    let named = named(&ctx, "films");
    assert!(matches!(
        asked(&ctx, removing(films(), false), &held),
        Ok(AnnounceFiltered::Unconfirmed { name, .. }) if name == "films"
    ));
    assert_eq!(rules(&ctx).len(), 1);
    assert!(matches!(
        asked(&ctx, removing(Which::Id(named.id), true), &held),
        Ok(AnnounceFiltered::Removed { .. })
    ));
    assert!(rules(&ctx).is_empty());
    assert_eq!(
        refusal(asked(&ctx, removing(films(), true), &held)),
        Some((announce::NO_SUCH_FILTER, None))
    );
}

#[test]
fn a_filter_made_by_hand_is_taken_over_by_its_name_once_it_is_given_a_limit() {
    let ctx = machine("filters-amended-theirs");
    let held = holding(vec![theirs(0)]);
    let amend = |limit: Option<DraftedLimit>| FilterAction::Amend {
        name: "by hand".to_owned(),
        change: Box::new(FilterChange {
            limit,
            ..FilterChange::default()
        }),
        confirm: true,
    };
    assert_eq!(
        refusal(asked(&ctx, amend(None), &held)),
        Some((announce::NO_FILTER_LIMIT, Some("limit".to_owned())))
    );
    let limited = drafted("by hand").limit;
    assert!(asked(&ctx, amend(limited), &held).is_ok());
    assert_eq!(rules(&ctx).len(), 1);
}

#[test]
fn a_removal_not_agreed_to_is_refused_for_what_would_refuse_it_agreed_to() {
    let ctx = machine("filters-unconfirmed");
    let held = holding(vec![theirs(0)]);
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let stale = FilterAction::Remove {
        which: Which::Name("films".to_owned()),
        revision: Some("older".to_owned()),
        confirm: false,
    };
    assert_eq!(
        refusal(asked(&ctx, stale, &held)),
        Some((announce::FILTER_CHANGED, None))
    );
    let not_ours = removing(Which::Name("by hand".to_owned()), false);
    assert_eq!(
        refusal(asked(&ctx, not_ours, &held)),
        Some((announce::NOT_OURS, None))
    );
}

#[test]
fn a_name_two_filters_made_by_hand_share_names_neither() {
    let ctx = machine("filters-ambiguous");
    let second = Seen {
        id: "8".to_owned(),
        ..theirs(0)
    };
    let held = holding(vec![theirs(0), second]);
    let amend = FilterAction::Amend {
        name: "by hand".to_owned(),
        change: Box::new(FilterChange {
            limit: drafted("by hand").limit,
            ..FilterChange::default()
        }),
        confirm: true,
    };
    assert_eq!(
        refusal(asked(&ctx, amend, &held)),
        Some((announce::BAD_FILTER, Some("name".to_owned())))
    );
    assert!(rules(&ctx).is_empty());
}

#[test]
fn switching_on_a_filter_that_wants_nothing_says_it_takes_everything() {
    let ctx = machine("filters-switched-wide");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let switch = FilterAction::Switch {
        which: Which::Name("films".to_owned()),
        revision: None,
        enabled: true,
    };
    assert!(matches!(
        asked(&ctx, switch, &held),
        Ok(crate::model::AnnounceFiltered::Kept {
            takes_everything: true,
            ..
        })
    ));
}

#[test]
fn a_filter_saved_again_as_it_was_read_is_kept_under_the_id_it_had() {
    let ctx = machine("filters-saved-again");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let read = named(&ctx, "films");
    let again = |revision: &str| FilterAction::Save {
        drafted: Box::new(drafted("movies")),
        replaces: Some((read.id.clone(), revision.to_owned())),
        confirm: false,
    };
    assert_eq!(
        refusal(asked(&ctx, again("older"), &held)),
        Some((announce::FILTER_CHANGED, None))
    );
    let revision = read.revision.clone().unwrap_or_default();
    assert!(asked(&ctx, again(&revision), &held).is_ok());
    let kept = rules(&ctx);
    assert_eq!(kept.len(), 1);
    assert!(kept
        .iter()
        .all(|rule| rule.id == read.id && rule.name == "movies"));
}
