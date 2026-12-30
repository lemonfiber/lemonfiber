use std::sync::Arc;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;
use serde_json::json;

use super::store::{kept, refiltered};
use super::*;
use crate::config::Settings;
use crate::ports::service::{CapPer, ChoiceDestination, RuleCap};

const TRACKER: &str = "a-tracker";
const CURATOR: &str = "Films";

fn machine(name: &str) -> Ctx {
    let scratch = Scratch::named(name);
    let dir = scratch.to_path_buf();
    let _ = std::fs::create_dir_all(dir.join("config"));
    crate::test_support::a_context()
        .holding(scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            stack_dir: Some(dir.join("data").join("stack")),
            ..Settings::default()
        })
        .build()
        .with_random(Arc::new(Chance::cycling()))
}

fn holding(filters: Vec<Seen>) -> Holds {
    Holds {
        choices: AnnounceChoices {
            trackers: vec![TRACKER.to_owned()],
            destinations: vec![ChoiceDestination {
                name: CURATOR.to_owned(),
                curates: true,
            }],
            resolutions: vec!["1080p".to_owned()],
            sources: vec!["WEB-DL".to_owned()],
            codecs: vec!["x265".to_owned()],
        },
        filters,
    }
}

fn theirs(beyond: usize) -> Seen {
    Seen {
        id: "7".to_owned(),
        drafted: DraftedFilter {
            limit: None,
            ..drafted("by hand")
        },
        revision: "read".to_owned(),
        ours: false,
        beyond,
    }
}

fn drafted(name: &str) -> DraftedFilter {
    DraftedFilter {
        name: name.to_owned(),
        enabled: true,
        trackers: vec![TRACKER.to_owned()],
        destination: CURATOR.to_owned(),
        limit: Some(DraftedLimit {
            grabs: 5.into(),
            per: "day".to_owned(),
        }),
        wants: AnnounceWants::default(),
        priority: 0,
    }
}

fn wanting(change: impl FnOnce(&mut AnnounceWants)) -> DraftedFilter {
    let mut draft = drafted("films");
    change(&mut draft.wants);
    draft
}

/// The code and the field a refusal names.
fn refusal<T: std::fmt::Debug>(
    came_to: Result<T, Box<Problem>>,
) -> Option<(crate::error::Code, Option<String>)> {
    came_to.err().map(|problem| (problem.code, problem.field))
}

fn named(ctx: &Ctx, name: &str) -> Named {
    kept(ctx)
        .ok()
        .and_then(|filters| {
            filters
                .iter()
                .find(|one| one.rule.name == name)
                .map(|one| Named {
                    id: one.rule.id.clone(),
                    revision: Some(one.revision.clone()),
                })
        })
        .unwrap_or_else(|| Named {
            id: String::new(),
            revision: None,
        })
}

fn rules(ctx: &Ctx) -> Vec<AnnounceRule> {
    kept(ctx)
        .map(|filters| filters.iter().map(|one| one.rule.clone()).collect())
        .unwrap_or_default()
}

fn journal(ctx: &Ctx) -> Vec<Change> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default()
}

#[test]
fn a_filter_saved_is_kept_whole_and_journalled_and_one_wanting_nothing_is_warned_of() {
    let ctx = machine("filters-saved");
    let saved = saved(&ctx, &drafted(" films "), None, Some(&holding(Vec::new())));
    assert!(saved.as_ref().is_ok_and(|saved| saved.takes_everything));
    let rules = rules(&ctx);
    assert_eq!(rules.len(), 1);
    assert!(rules.iter().all(|rule| rule.name == "films"
        && rule.cap
            == RuleCap {
                grabs: 5,
                per: CapPer::Day
            }));
    let journalled = journal(&ctx);
    assert!(matches!(
        journalled.as_slice(),
        [Change { operation, target, kind: Kind::Filtered { previous: None, current: Some(_), .. }, .. }]
            if operation == OPERATION && target == "films"
    ));
}

#[test]
fn a_rehearsal_refuses_as_a_save_does_and_keeps_nothing() {
    let mut ctx = machine("filters-rehearsed");
    ctx.dry_run = true;
    let held = holding(Vec::new());
    let wants = wanting(|wants| wants.words = vec!["remux".to_owned()]);
    assert!(saved(&ctx, &wants, None, Some(&held)).is_ok_and(|saved| !saved.takes_everything));
    assert!(rules(&ctx).is_empty());
    assert!(journal(&ctx).is_empty());
    let mut unlimited = drafted("films");
    unlimited.limit = None;
    assert_eq!(
        refusal(saved(&ctx, &unlimited, None, Some(&held))),
        Some((announce::NO_FILTER_LIMIT, Some("limit".to_owned())))
    );
}

#[test]
fn a_limit_that_is_no_whole_number_from_one_in_a_window_is_refused() {
    let ctx = machine("filters-limits");
    let held = holding(Vec::new());
    for (grabs, per) in [
        (json!(0), "day"),
        (json!(-1), "day"),
        (json!(1.5), "day"),
        (json!(4_294_967_296_u64), "day"),
        (json!(5), "month"),
    ] {
        let mut draft = drafted("films");
        draft.limit = serde_json::from_value(json!({ "grabs": grabs, "per": per })).ok();
        assert_eq!(
            refusal(saved(&ctx, &draft, None, Some(&held))),
            Some((announce::BAD_LIMIT, Some("limit".to_owned()))),
            "{grabs} a {per}"
        );
    }
    assert!(rules(&ctx).is_empty());
}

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
fn a_name_another_filter_has_is_refused_whoever_made_it() {
    let ctx = machine("filters-names");
    let held = holding(vec![theirs(0)]);
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    for name in ["films", "by hand"] {
        assert_eq!(
            refusal(saved(&ctx, &drafted(name), None, Some(&held))),
            Some((announce::FILTER_NAME_TAKEN, Some("name".to_owned())))
        );
    }
    let again = named(&ctx, "films");
    assert!(saved(&ctx, &drafted("films"), Some(&again), Some(&held)).is_ok());
}

#[test]
fn a_save_a_switch_and_a_removal_of_a_filter_changed_since_are_refused_and_change_nothing() {
    let ctx = machine("filters-stale");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let stale = named(&ctx, "films");
    assert!(switched(&ctx, &stale, false, Some(&held)).is_ok());
    let now = kept(&ctx).ok();
    let changed = Some((announce::FILTER_CHANGED, None));
    assert_eq!(
        refusal(saved(&ctx, &drafted("series"), Some(&stale), Some(&held))),
        changed
    );
    assert_eq!(refusal(switched(&ctx, &stale, true, Some(&held))), changed);
    assert_eq!(refusal(removed(&ctx, &stale, Some(&held))), changed);
    assert_eq!(kept(&ctx).ok(), now);
    assert_eq!(journal(&ctx).len(), 2);
}

#[test]
fn every_change_gives_a_filter_a_revision_it_never_had_and_none_leaves_it() {
    let ctx = machine("filters-revisions");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let first = named(&ctx, "films");
    assert!(switched(&ctx, &first, true, Some(&held)).is_ok());
    assert_eq!(named(&ctx, "films"), first);
    assert!(switched(&ctx, &first, false, Some(&held)).is_ok());
    let second = named(&ctx, "films");
    assert_ne!(second.revision, first.revision);
    assert!(switched(&ctx, &second, true, Some(&held)).is_ok());
    assert_ne!(named(&ctx, "films").revision, first.revision);
}

#[test]
fn a_filter_lemonfiber_did_not_make_is_neither_switched_nor_removed() {
    let ctx = machine("filters-theirs");
    let held = holding(vec![theirs(0)]);
    let one = Named {
        id: "7".to_owned(),
        revision: Some("read".to_owned()),
    };
    let theirs_to_change = Some((announce::NOT_OURS, None));
    assert_eq!(
        refusal(switched(&ctx, &one, false, Some(&held))),
        theirs_to_change
    );
    assert_eq!(refusal(removed(&ctx, &one, Some(&held))), theirs_to_change);
    assert_eq!(
        refusal(removed(&ctx, &one, None)),
        Some((announce::NO_SUCH_FILTER, None))
    );
}

#[test]
fn a_filter_is_taken_over_as_it_was_read_and_only_where_nothing_of_it_would_be_lost() {
    let ctx = machine("filters-taken-over");
    let one = |revision: &str| Named {
        id: "7".to_owned(),
        revision: Some(revision.to_owned()),
    };
    let draft = drafted("by hand");
    let held = holding(vec![theirs(2)]);
    assert_eq!(
        refusal(saved(&ctx, &draft, Some(&one("read")), Some(&held))),
        Some((announce::SET_IN_WATCHER, None))
    );
    let held = holding(vec![theirs(0)]);
    assert_eq!(
        refusal(saved(&ctx, &draft, Some(&one("older")), Some(&held))),
        Some((announce::FILTER_CHANGED, None))
    );
    assert!(rules(&ctx).is_empty());
    assert!(saved(&ctx, &draft, Some(&one("read")), Some(&held)).is_ok());
    assert!(rules(&ctx).iter().all(|rule| rule.id != "7"));
    assert_eq!(rules(&ctx).len(), 1);
}

#[test]
fn a_change_is_undone_only_while_what_it_left_is_what_is_kept() {
    let ctx = machine("filters-undone");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    assert!(removed(&ctx, &named(&ctx, "films"), Some(&held)).is_ok());
    assert!(rules(&ctx).is_empty());
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let changes = journal(&ctx);
    let undone: Vec<_> = changes
        .iter()
        .rev()
        .filter_map(|change| match change.undo().action {
            crate::journal::Action::Refilter { id, value, left } => {
                refiltered(&env, &id, value.as_deref(), left.as_deref()).ok()
            }
            _ => None,
        })
        .collect();
    assert_eq!(undone, vec![None, None]);
    assert!(rules(&ctx).is_empty());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let kept_now = rules(&ctx);
    let left_as_it_is = kept_now
        .first()
        .and_then(|rule| refiltered(&env, &rule.id, None, None).ok())
        .flatten();
    assert_eq!(left_as_it_is.as_deref(), Some("the announce filter films"));
    assert_eq!(rules(&ctx), kept_now);
}

#[test]
fn a_machine_with_no_randomness_makes_no_filter() {
    let ctx = machine("filters-unrandom").with_random(Arc::new(Chance::exactly(None)));
    assert_eq!(
        refusal(saved(
            &ctx,
            &drafted("films"),
            None,
            Some(&holding(Vec::new()))
        )),
        Some((announce::NO_FILTER_ID, None))
    );
    assert!(rules(&ctx).is_empty());
}

fn asked(
    ctx: &Ctx,
    action: FilterAction,
    held: &Holds,
) -> Result<crate::model::AnnounceFiltered, Box<Problem>> {
    commanded(ctx, action, Some(held))
}

fn removing(which: Which, confirm: bool) -> FilterAction {
    FilterAction::Remove {
        which,
        revision: None,
        confirm,
    }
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
fn a_new_filter_whose_id_another_has_is_refused_and_the_other_is_left_as_it_is() {
    let ctx = machine("filters-same-id");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let before = rules(&ctx);
    assert_eq!(
        refusal(saved(&ctx, &drafted("series"), None, Some(&held))),
        Some((announce::NO_FILTER_ID, None))
    );
    assert_eq!(rules(&ctx), before);
}

#[test]
fn a_record_of_the_filters_that_cannot_be_read_is_not_written_over_by_an_undo() {
    let ctx = machine("filters-damaged");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let at = env.with_file_name(crate::config::paths::ANNOUNCE_FILTERS);
    assert!(std::fs::write(&at, "{").is_ok());
    assert!(refiltered(&env, "a", None, None).is_err());
    assert_eq!(std::fs::read_to_string(&at).ok().as_deref(), Some("{"));
    assert!(std::fs::remove_file(&at).is_ok());
    assert!(std::fs::create_dir(&at).is_ok());
    assert!(refiltered(&env, "a", None, None).is_err());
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

#[test]
fn a_filter_with_nowhere_to_keep_it_or_to_record_it_is_not_said_to_be_saved() {
    let held = holding(Vec::new());
    let mut nowhere = machine("filters-nowhere");
    nowhere.settings.env_file = None;
    assert!(saved(&nowhere, &drafted("films"), None, Some(&held)).is_err());
    let mut unrecorded = machine("filters-unrecorded");
    unrecorded.settings.stack_dir = None;
    assert_eq!(
        refusal(saved(&unrecorded, &drafted("films"), None, Some(&held))),
        Some((crate::error::codes::undo::CANNOT_SUCCEED, None))
    );
    assert_eq!(rules(&unrecorded).len(), 1);
}

#[test]
fn an_undo_that_cannot_hold_the_record_puts_nothing_back() {
    let ctx = machine("filters-unheld");
    let file = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(&file, "").is_ok());
    assert!(refiltered(&file.join(".env"), "a", None, None).is_err());
}
