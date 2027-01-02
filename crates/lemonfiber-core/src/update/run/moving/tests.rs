use super::{Read, UNRECORDED, found, held, refused, stepped, taken_alone, unwatched, updates};
use crate::app::plugins::MoveOffered;
use crate::doctor::{Category, Finding, Verdict};
use crate::plugin::{Changed, Restored, Update, Verification};
use crate::test_support::a_plugin_act;

/// A plugin left alone for want of room says how much, and what to do; one whose copy could not
/// be made says what it came to.
#[test]
fn a_plugin_without_room_for_its_update_says_what_to_free() {
    use crate::error::codes::update::BACKUP_NOT_MADE;
    use crate::error::{Problem, Remedy};
    let short = Problem::new(
        BACKUP_NOT_MADE,
        "books was not moved",
        "It takes 2.0 GiB",
        Remedy::new("Free 1.0 GiB"),
    );
    assert_eq!(
        refused(&short),
        "books was not moved. It takes 2.0 GiB. Free 1.0 GiB"
    );
    assert_eq!(
        refused(&short.clone().caused_by(short)),
        "books was not moved"
    );
}

/// An install that answered with nothing to record took no move, and says so.
#[tokio::test]
async fn an_install_answering_with_nothing_to_record_took_no_move() {
    let nothing = crate::app::plugins::plugins(
        &crate::test_support::a_context().build(),
        &crate::app::plugins::Asked::Recorded,
    )
    .await;

    assert_eq!(
        nothing.map(|installs| held(&installs)).ok(),
        Some(Err(UNRECORDED.to_owned()))
    );
}

/// A move whose install lists an approval that was not given is not taken, and stays on
/// offer naming the approval, before its install is asked anything.
#[tokio::test]
async fn a_move_whose_approval_was_not_given_is_left_on_offer_naming_it() {
    let ctx = crate::test_support::a_context().build();
    let read = [Read {
        offered: MoveOffered {
            plugin: "jellyfin".to_owned(),
            service: "jellyfin".to_owned(),
            configured_by: None,
            from: None,
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            interrupts: Vec::new(),
            taking: Vec::new(),
            approvals: vec!["render@jellyfin".to_owned()],
        },
        agreement: Ok("its-install".to_owned()),
        taking: Vec::new(),
        approvals: vec!["render@jellyfin".to_owned()],
        standing: Vec::new(),
        changes: Vec::new(),
        interrupts: Vec::new(),
        watched: None,
    }];

    let moved = taken_alone(&ctx, &read, &[]).await;

    let [one] = moved.as_slice() else {
        unreachable!("one move was offered, so one is said: {moved:?}")
    };
    assert!(!one.taken);
    assert!(
        one.why
            .as_ref()
            .is_some_and(|why| why.why().contains("render@jellyfin")),
        "{one:?}"
    );
}

/// A plugin whose service has been through a later version than the one it would be updated
/// to is not updated, says why, and is nothing a backup is made for.
#[tokio::test]
async fn an_update_to_an_earlier_version_than_a_service_has_been_through_is_not_taken() {
    let ctx = crate::test_support::a_context().build();
    let reading = |to: &str| Read {
        offered: MoveOffered {
            plugin: "seerr".to_owned(),
            service: "seerr".to_owned(),
            configured_by: None,
            from: Some("0.21.0".to_owned()),
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            interrupts: Vec::new(),
            taking: Vec::new(),
            approvals: Vec::new(),
        },
        agreement: Ok("its-update".to_owned()),
        taking: Vec::new(),
        approvals: Vec::new(),
        standing: Vec::new(),
        changes: crate::update::change("seerr", "3.4.0", to)
            .into_iter()
            .collect(),
        interrupts: Vec::new(),
        watched: None,
    };

    let moved = taken_alone(&ctx, &[reading("3.3.0")], &[]).await;

    let [one] = moved.as_slice() else {
        unreachable!("one update was offered, so one is said: {moved:?}")
    };
    assert!(!one.taken);
    assert_eq!(one.from.as_deref(), Some("0.21.0"));
    assert!(
        one.why
            .as_ref()
            .map(crate::error::Reason::why)
            .is_some_and(|why| why.starts_with("of seerr: ") && why.contains("3.4.0")),
        "{one:?}"
    );
    assert!(!updates(&[reading("3.3.0")], &[]));
    assert!(updates(&[reading("3.5.0")], &[]));
}

/// An update of a plugin says it can be undone, and one of a guard, which stays on its
/// plugin, does not.
#[test]
fn an_update_of_a_guard_is_no_step_an_undo_walks_back() {
    let ctx = crate::test_support::a_context().build();
    let at = |plugin: &str, tag: &str| {
        let mut placed = crate::test_support::a_placed(plugin, &[], None);
        tag.clone_into(&mut placed.tag);
        crate::test_support::an_installed(plugin, vec![placed])
    };
    let irreversible = |plugin: &str| -> Vec<bool> {
        stepped(&ctx, &at(plugin, "1.0.0"), &at(plugin, "2.0.0"))
            .iter()
            .map(|step| step.irreversible)
            .collect()
    };

    assert_eq!(irreversible("kiosk"), vec![false]);
    assert_eq!(irreversible("decline"), vec![true]);
}

/// An install that was taken back names each check of the stack's it broke.
#[test]
fn an_install_taken_back_names_each_check_it_broke() {
    let mut installs = a_plugin_act("seerr", false);
    if let Some(install) = installs.install.as_mut() {
        install.verified = Some(Verification {
            broke: vec![Changed {
                now: Finding::in_category(
                    Category::Services,
                    "service.door",
                    "it answers",
                    Verdict::Pass { note: None },
                ),
                before: None,
            }],
            unsettled: Vec::new(),
        });
    }

    assert_eq!(
        held(&installs),
        Err("its install was taken back over service.door".to_owned())
    );
}

/// What a check found is said with its name, so whoever reads why nothing moved need not run
/// the check again to learn it.
#[test]
fn a_check_an_update_broke_is_named_with_what_it_found() {
    let problem = crate::error::Problem::new(
        crate::error::codes::lockout::UNLOOKED,
        "the decline service does not answer",
        "nothing is known of it",
        crate::error::Remedy::new("Start it again"),
    );
    let finding = |verdict| {
        Finding::in_category(Category::Services, "services.locked-out", "locked", verdict)
    };

    let said = "services.locked-out (the decline service does not answer)";
    assert_eq!(found(&finding(Verdict::Warn(problem.clone()))), said);
    assert_eq!(found(&finding(Verdict::Fail(problem))), said);
}

/// An update that was stopped says why, and that the version it replaced does not run where
/// it could not be brought back.
#[test]
fn an_update_that_was_stopped_says_why_and_what_does_not_run_again() {
    let mut installs = a_plugin_act("seerr", false);
    installs.update = installs.install.take().map(|install| {
        Box::new(Update {
            carried_over: crate::model::CarriedOver::default(),
            plugin: "seerr".to_owned(),
            from: "0.18.0".to_owned(),
            to: "0.20.0".to_owned(),
            interrupts: Vec::new(),
            went_back: crate::app::putting_back::Reversal::default(),
            install: *install,
            steps: Vec::new(),
            reshipped: Vec::new(),
            stopped: Some("no image".to_owned()),
            restored: Some(Restored {
                version: "0.18.0".to_owned(),
                placed: true,
                running: false,
            }),
        })
    });

    assert_eq!(
        held(&installs),
        Err("its update was put back: no image; version 0.18.0 is not running again".to_owned())
    );
}

/// What the outside watcher would lose is said of each move on offer on a reading alone, and
/// what it lost to each move taken on every run.
#[test]
fn what_the_watcher_loses_is_said_of_each_move() {
    let would = |said: &str| Read {
        offered: MoveOffered {
            plugin: "sonarr".to_owned(),
            service: "sonarr".to_owned(),
            configured_by: None,
            from: None,
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            interrupts: Vec::new(),
            taking: Vec::new(),
            approvals: Vec::new(),
        },
        agreement: Ok("its-install".to_owned()),
        taking: Vec::new(),
        approvals: Vec::new(),
        standing: Vec::new(),
        changes: Vec::new(),
        interrupts: Vec::new(),
        watched: Some(said.to_owned()),
    };
    let read = [would("would lose one"), would("would lose another")];
    let moved = [super::Moved {
        plugin: "gate".to_owned(),
        service: "gate".to_owned(),
        from: None,
        taken: true,
        why: None,
        unsettled: Vec::new(),
        watched: Some("lost a third".to_owned()),
    }];

    assert_eq!(
        unwatched(&read, true, moved.iter()).as_deref(),
        Some("would lose one. would lose another. lost a third")
    );
    assert_eq!(
        unwatched(&read, false, moved.iter()).as_deref(),
        Some("lost a third")
    );
}
