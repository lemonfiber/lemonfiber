use std::path::Path;

use super::{by_hand, destroyed, ran, remove, said, Went};
use crate::app::engine::claimed;
use crate::app::Waiting;
use crate::model::StillGoing;
use crate::platform::Environment;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::Output;
use crate::test_support::{spoke, Recording, Reporting};
use crate::uninstall::{Item, Manifest, Removal, Sort, Tier};

/// Running a program is driven here as well as from `tests/`: this crate is
/// compiled twice, and a step reached only from outside is counted by the copy
/// that never reached it as never run.
#[tokio::test]
async fn running_a_program_that_failed_carries_its_sentence_back() {
    let ctx = crate::test_support::a_context()
        .runner(std::sync::Arc::new(crate::test_support::Scripted(Ok(
            crate::ports::process::Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "no such container".to_owned(),
            },
        ))))
        .build();
    let went = ran(&ctx, &["docker".to_owned(), "rm".to_owned()]).await;
    // The program's own sentence is what finishes the step by hand, so it is kept
    // rather than replaced with a code the operator can do nothing with.
    assert_eq!(went, Err("no such container".to_owned()));
}

/// A machine on which a run of a service on its schedule is going, and what it was asked for.
fn with_a_run_going(name: &str) -> (crate::app::Ctx, std::sync::Arc<Recording>) {
    let once = Reporting::holding(&["recyclarr"], Lifecycle::Running, Health::None).running_once();
    let runner = std::sync::Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = crate::app::fixtures::ctx_at(name);
    ctx.seams.engine = std::sync::Arc::new(once);
    ctx.seams.runner = runner.clone();
    (ctx, runner)
}

/// A run that does not end refuses a removal of the files before anything stops, since the
/// backup it makes copies what that run may be writing.
#[tokio::test(start_paused = true)]
async fn a_removal_of_the_files_a_run_stands_in_the_way_of_stops_nothing() {
    for tier in [Tier::Configuration, Tier::Media] {
        let (ctx, runner) = with_a_run_going("removal-behind-a-run");

        let refused = remove(&ctx, tier, &holding(Vec::new()), Waiting::Never).await;

        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(crate::error::codes::life::RUN_STILL_GOING)
        );
        assert!(runner.seen().is_empty(), "{:?}", runner.seen());
    }
}

/// While another run holds the stack to the end of the wait, a removal is refused before
/// anything stops, at every tier.
#[tokio::test(start_paused = true)]
async fn a_removal_of_a_stack_another_run_holds_stops_nothing() {
    for tier in [Tier::Stop, Tier::Services, Tier::Configuration, Tier::Media] {
        let (mut ctx, runner) = with_a_run_going("removal-of-a-held-stack");
        ctx.seams.filesystem =
            std::sync::Arc::new(lemonfiber_fixtures::remembering::Remembering::default());
        let holder = claimed(&ctx, "up").await;

        let refused = remove(&ctx, tier, &holding(Vec::new()), Waiting::Never).await;

        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(crate::error::codes::life::ALREADY_WORKING),
            "{tier:?}"
        );
        assert!(runner.seen().is_empty(), "{:?}", runner.seen());
        assert!(holder.is_ok(), "{tier:?}");
    }
}

/// A removal that takes no file stops the stack without waiting, and names the run that goes
/// on with what ends it, which is nothing it could not take.
#[tokio::test(start_paused = true)]
async fn a_stop_with_a_run_going_stops_the_stack_and_names_the_run() {
    for (tier, word) in [(Tier::Stop, "stop"), (Tier::Services, "down")] {
        let (ctx, runner) = with_a_run_going("stop-beside-a-run");
        let began = tokio::time::Instant::now();

        let stopped = remove(&ctx, tier, &holding(Vec::new()), Waiting::Never).await;

        assert!(began.elapsed() < std::time::Duration::from_secs(60));
        let ran = runner.seen();
        assert!(
            ran.iter().any(|argv| argv.iter().any(|one| one == word)),
            "{ran:?}"
        );
        assert!(
            stopped.as_ref().is_ok_and(|(removal, still_going)| {
                matches!(removal, Removal::Complete { .. })
                    && *still_going
                        == [StillGoing {
                            service: "recyclarr".to_owned(),
                            stop: "docker stop id-recyclarr".to_owned(),
                        }]
            }),
            "{stopped:?}"
        );
    }
}

/// A manifest holding exactly these lines, since nothing else here is read.
fn holding(items: Vec<Item>) -> Manifest {
    Manifest {
        tier: Tier::Configuration,
        removes: String::new(),
        keeps: String::new(),
        items,
        bytes: 0,
        foreign: Vec::new(),
        volume: None,
        coming: Vec::new(),
        coming_unread: Vec::new(),
        outside: Vec::new(),
        backup: None,
        backups: None,
        confidence: crate::uninstall::Confidence::whole(),
        agreement: String::new(),
    }
}

/// A line naming a path, with whether it holds a credential and whether it goes.
fn path(name: &str, secret: bool, kept: Option<&str>) -> Item {
    Item {
        name: name.to_owned(),
        sort: Sort::Path,
        what: "a path".to_owned(),
        bytes: Some(1),
        kept: kept.map(str::to_owned),
        secret,
    }
}

#[test]
fn what_is_said_destroyed_is_what_held_a_credential_and_went() {
    let manifest = holding(vec![
        path("/cfg/.env", true, None),
        path("/cfg/journal.jsonl", false, None),
        path("/cfg/admission.json", true, Some("could not be confirmed")),
    ]);

    assert_eq!(destroyed(&manifest), vec!["/cfg/.env".to_owned()]);
}

/// A run that destroyed no credential says so by naming none, rather than by
/// naming everything it touched.
#[test]
fn a_removal_that_took_no_credential_names_none() {
    assert!(destroyed(&holding(vec![path("/cfg/journal.jsonl", false, None)])).is_empty());
}

#[test]
fn a_step_that_worked_is_recorded_apart_from_one_that_did_not() {
    let mut went = Went::default();
    went.step("/cfg", "rm -rf /cfg".to_owned(), Ok(()));
    went.step(
        "/data",
        "rm -rf /data".to_owned(),
        Err("permission denied".to_owned()),
    );

    assert_eq!(went.gone, vec!["/cfg".to_owned()]);
    assert_eq!(went.left.len(), 1);
    let left = went.left.first().cloned();
    assert_eq!(
        left.as_ref().map(|left| left.why.clone()),
        Some("permission denied".to_owned())
    );
    assert_eq!(
        left.map(|left| left.by_hand),
        Some("rm -rf /data".to_owned())
    );
}

#[test]
fn a_program_that_failed_keeps_its_own_words() {
    assert_eq!(
        said(&Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "  image is in use by a container\n".to_owned(),
        }),
        "image is in use by a container"
    );
}

/// A program that failed silently is still reported, because "it did not work
/// and said nothing" is what the operator is owed rather than an empty string.
#[test]
fn a_program_that_failed_silently_still_reports_that_it_failed() {
    let quiet = said(&Output {
        status: Some(137),
        stdout: String::new(),
        stderr: "   ".to_owned(),
    });

    assert!(quiet.contains("137"), "{quiet}");
    assert!(quiet.contains("said nothing"), "{quiet}");
}

/// The instruction is per-platform, and on no platform does it escalate.
#[test]
fn no_instruction_for_lemonfibers_own_files_asks_for_administrative_rights() {
    let platforms = [
        Environment::MacOs,
        Environment::LinuxNative,
        Environment::LinuxDesktop,
        Environment::Windows,
        Environment::Unsupported,
    ];
    assert_eq!(platforms.len(), 5);

    for environment in platforms {
        let said = by_hand(environment, Path::new("/home/op/.config/lemonfiber"));
        assert!(
            !said.contains("sudo") && !said.contains("Administrator"),
            "{environment:?} is told to escalate: {said}"
        );
        assert!(
            said.contains("owns it"),
            "{environment:?} is not told whose account to use: {said}"
        );
        assert!(said.contains("/home/op/.config/lemonfiber"), "{said}");
    }
}

#[test]
fn windows_is_given_a_windows_command_and_the_rest_are_not() {
    assert!(by_hand(Environment::Windows, Path::new("/a")).starts_with("Remove-Item"));
    assert!(by_hand(Environment::MacOs, Path::new("/a")).starts_with("rm -rf"));
}

/// A stop that did not work names what still runs.
#[tokio::test(start_paused = true)]
async fn a_stop_that_did_not_work_names_what_still_runs() {
    let mut ctx = crate::app::fixtures::ctx_at("stop-refused");
    ctx.seams.engine = std::sync::Arc::new(Reporting::holding(
        &["jellyfin"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx.seams.runner = std::sync::Arc::new(Recording::answering(Ok(Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "no".to_owned(),
    })));

    let stopped = remove(&ctx, Tier::Stop, &holding(Vec::new()), Waiting::Never).await;

    assert!(
        stopped.as_ref().is_ok_and(|(removal, _)| matches!(
            removal,
            Removal::Partial { left, .. }
                if left.iter().any(|one| one.why.contains("still running: jellyfin"))
        )),
        "{stopped:?}"
    );
}
