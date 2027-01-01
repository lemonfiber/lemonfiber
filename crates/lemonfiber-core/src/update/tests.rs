use super::{Applied, Change, Earlier, Ending, Reversal, State, changes, state};
use crate::migration::tests::{image, ours};
use crate::migration::version::Jump;

/// What updating one service, standing on `running` and pinned at `pinned`, comes
/// to — or nothing where that service would not move.
fn moving(running: &str, pinned: &str) -> Option<Change> {
    let images = [image(
        &[&format!("lscr.io/linuxserver/sonarr:{running}")],
        &["lemonfiber"],
    )];
    let pins = [ours("sonarr", "lscr.io/linuxserver/sonarr", pinned, None)];
    changes(&pins, &images, "lemonfiber").into_iter().next()
}

#[test]
fn a_service_standing_on_its_pin_is_not_a_change_at_all() {
    assert_eq!(moving("4.0.15", "4.0.15"), None);
}

#[test]
fn an_available_update_names_both_versions_and_the_size_of_the_step() {
    let change = moving("4.0.15", "4.1.0");
    let read = change.map(|one| (one.current, one.target, one.jump, one.irreversible));
    assert_eq!(
        read,
        Some(("4.0.15".to_owned(), "4.1.0".to_owned(), Jump::Minor, true))
    );
}

#[test]
fn a_major_step_is_told_apart_from_the_two_below_it() {
    let major = moving("4.0.15", "5.0.0").map(|one| one.jump);
    let patch = moving("4.0.15", "4.0.16").map(|one| one.jump);
    assert_eq!(major, Some(Jump::Major));
    assert_eq!(patch, Some(Jump::Patch));
}

#[test]
fn the_step_says_only_the_backup_leads_back_before_it_is_taken() {
    let said = moving("4.0.15", "4.1.0")
        .map(|one| one.because)
        .unwrap_or_default();
    assert!(
        said.contains("only restoring the backup") && said.contains("leads back to 4.0.15"),
        "{said}"
    );
}

/// A step of an update that keeps the earlier version says until when it can be undone and
/// what that sets aside.
#[test]
fn a_step_whose_earlier_version_is_kept_says_for_how_long() {
    for (days, how_long) in [
        (None, "for as long as the history holds the update:"),
        (Some(1), "for 1 day at most:"),
        (Some(30), "for 30 days at most:"),
    ] {
        let (irreversible, because) = left(Earlier::of(false, false, days));
        assert!(!irreversible, "{because}");
        assert!(
            because.contains("4.0.15 is kept with its data"),
            "{because}"
        );
        assert!(because.contains(how_long), "{because}");
        assert!(
            because.contains("sets aside what was stored since"),
            "{because}"
        );
    }
}

/// A step nothing undoes says why, and what restoring the backup comes to.
#[test]
fn a_step_nothing_undoes_says_why_and_what_a_restore_comes_to() {
    for (earlier, why, restored) in [
        (
            Earlier::of(false, false, Some(0)),
            "as you set it",
            "leads back to 4.0.15",
        ),
        (
            Earlier::of(false, true, None),
            "4.0.15 was withdrawn",
            "handed no credential",
        ),
        (
            Earlier::of(true, true, Some(30)),
            "lemonfiber's own guards",
            "until the stack next starts",
        ),
    ] {
        let (irreversible, because) = left(earlier);
        assert!(irreversible, "{because}");
        assert!(because.contains(why), "{because}");
        assert!(because.contains("restoring the backup"), "{because}");
        assert!(because.contains(restored), "{because}");
    }
}

/// A step that is refused says why it is, whatever an update would keep.
#[test]
fn a_refused_step_says_nothing_of_going_back() {
    let refused = moving("4.1.0", "4.0.15");
    assert_eq!(
        refused.clone().map(|one| one.leaving(Earlier::WhileHeld)),
        refused
    );
}

/// Whether a step whose update leaves `earlier` is irreversible, and what it says.
fn left(earlier: Earlier) -> (bool, String) {
    moving("4.0.15", "4.1.0")
        .map(|one| one.leaving(earlier))
        .map(|one| (one.irreversible, one.because))
        .unwrap_or_default()
}

#[test]
fn a_pin_older_than_what_is_running_is_refused_rather_than_attempted() {
    let change = moving("4.1.0", "4.0.15");
    let read = change.map(|one| (one.refused, one.irreversible));
    assert_eq!(read, Some((true, false)));
}

#[test]
fn a_new_build_of_the_release_running_is_offered_and_backed_up_first() {
    let change = moving("4.0.20.3014-ls326", "4.0.20.3014-ls327");
    let read = change.map(|one| (one.refused, one.irreversible));
    assert_eq!(read, Some((false, true)));
}

#[test]
fn a_build_tag_pin_older_than_what_is_running_is_refused() {
    let change = moving("4.1.0", "4.0.20.3014-ls327");
    let read = change.map(|one| (one.refused, one.irreversible));
    assert_eq!(read, Some((true, false)));
}

#[test]
fn versions_that_cannot_be_ordered_are_backed_up_rather_than_assumed_safe() {
    let change = moving("release-0.14.5", "0.14.6");
    let read = change.map(|one| (one.refused, one.irreversible, one.jump));
    assert_eq!(read, Some((false, true, Jump::Untellable)));
}

#[test]
fn a_service_the_engine_has_no_image_for_is_not_something_to_update() {
    let images = [image(
        &["lscr.io/linuxserver/sonarr:4.0.15"],
        &["somebody-else"],
    )];
    let pins = [ours("sonarr", "lscr.io/linuxserver/sonarr", "4.1.0", None)];
    assert!(changes(&pins, &images, "lemonfiber").is_empty());
}

#[test]
fn what_would_change_reads_in_a_settled_order() {
    let images = [
        image(&["lscr.io/linuxserver/sonarr:4.0.15"], &["lemonfiber"]),
        image(&["lscr.io/linuxserver/radarr:5.0.1"], &["lemonfiber"]),
    ];
    let pins = [
        ours("sonarr", "lscr.io/linuxserver/sonarr", "4.1.0", None),
        ours("radarr", "lscr.io/linuxserver/radarr", "5.1.0", None),
    ];
    let order: Vec<String> = changes(&pins, &images, "lemonfiber")
        .into_iter()
        .map(|one| one.service)
        .collect();
    assert_eq!(order, vec!["radarr".to_owned(), "sonarr".to_owned()]);
}

#[test]
fn a_service_that_never_ran_the_new_image_is_rolled_back_rather_than_restored() {
    assert_eq!(Ending::NotFetched.reversal(), Reversal::Rollback);
    assert_eq!(Ending::NotReached.reversal(), Reversal::Rollback);
}

#[test]
fn a_service_that_started_the_new_image_asks_for_the_backup_either_way() {
    assert_eq!(Ending::Updated.reversal(), Reversal::Restore);
    assert_eq!(Ending::NotStarted.reversal(), Reversal::Restore);
}

#[test]
fn what_one_service_came_to_carries_the_reversal_its_ending_allows() {
    let change = moving("4.0.15", "4.1.0");
    let applied = change.map(|one| Applied::ended(&one, Ending::NotStarted, Some("no".to_owned())));
    let read = applied.map(|one| (one.from, one.to, one.reversal, one.detail));
    assert_eq!(
        read,
        Some((
            "4.0.15".to_owned(),
            "4.1.0".to_owned(),
            Reversal::Restore,
            Some("no".to_owned())
        ))
    );
}

/// One service that ended `ending`, for the state readings below.
fn ended(service: &str, ending: Ending) -> Applied {
    Applied {
        service: service.to_owned(),
        from: "1.0".to_owned(),
        to: "2.0".to_owned(),
        ending,
        reversal: ending.reversal(),
        detail: None,
    }
}

#[test]
fn a_stack_on_every_pin_is_current_and_a_stack_off_one_has_updates() {
    let change = moving("4.0.15", "4.1.0");
    let waiting = change.map(|one| state(&[one], &[]));
    assert_eq!(state(&[], &[]), State::Current);
    assert_eq!(waiting, Some(State::UpdatesAvailable));
}

#[test]
fn a_run_is_told_apart_by_how_many_of_its_services_took_the_update() {
    let took = [ended("sonarr", Ending::Updated)];
    let some = [
        ended("sonarr", Ending::Updated),
        ended("radarr", Ending::NotStarted),
    ];
    let none = [ended("sonarr", Ending::NotFetched)];
    assert_eq!(state(&[], &took), State::Updated);
    assert_eq!(state(&[], &some), State::Partial);
    assert_eq!(state(&[], &none), State::Failed);
}

#[test]
fn what_a_run_came_to_reads_the_same_way_however_it_is_carried() {
    let one = ended("sonarr", Ending::Updated);
    assert_eq!(one.clone(), one);
    let written = serde_json::to_string(&State::Partial).ok();
    assert_eq!(written.as_deref(), Some("\"partial\""));
    let ending = serde_json::to_string(&Ending::NotReached).ok();
    assert_eq!(ending.as_deref(), Some("\"not-reached\""));
    let reversal = serde_json::to_string(&Reversal::Rollback).ok();
    assert_eq!(reversal.as_deref(), Some("\"rollback\""));
}
