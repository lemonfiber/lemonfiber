use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{refused, spoke, Recording, Reporting};
use lemonfiber_manifest::Manifest;

use super::{captured, parked, unparked};
use crate::app::Ctx;
use crate::error::Problem;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::Failure;
use crate::ports::Narrator;

/// A machine running a service of the stack and one the stack does not hold, whose engine
/// answers every command with `answer`.
fn machine(runner: &Arc<Recording>) -> Ctx {
    let mut ctx = crate::test_support::a_context().build();
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["caddy", "orphan"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx.seams.runner = Arc::clone(runner) as Arc<dyn crate::ports::process::Runner>;
    ctx
}

/// The words after the program of each command `runner` was given.
fn asked(runner: &Recording) -> Vec<Vec<String>> {
    runner
        .seen()
        .into_iter()
        .map(|argv| argv.into_iter().skip(1).collect())
        .collect()
}

/// What refused the backup of a stack this act holds, on which `ran` ran before.
async fn not_captured(ctx: &Ctx, manifest: &Manifest, ran: &[&str]) -> Option<Problem> {
    let ran: BTreeSet<String> = ran.iter().map(|&service| service.to_owned()).collect();
    let claim = crate::app::engine::claimed(ctx, "update").await.ok()?;
    captured(ctx, &claim, manifest, &ran)
        .await
        .err()
        .map(|refused| *refused)
}

/// Only what the project does not declare is stopped apart from it, and it is started again.
#[tokio::test]
async fn a_container_the_stack_does_not_hold_is_stopped_for_the_backup_and_started_again() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine(&runner);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    let held = parked(&ctx, &manifest).await;
    let ids: Vec<String> = held.iter().map(|one| one.id.clone()).collect();
    let down = unparked(&ctx, &held).await;

    assert!(down.is_empty(), "{down:?}");
    assert_eq!(ids, vec!["id-orphan".to_owned()]);
    assert_eq!(
        asked(&runner),
        vec![
            vec!["stop".to_owned(), "id-orphan".to_owned()],
            vec!["start".to_owned(), "id-orphan".to_owned()]
        ]
    );
}

/// One stopped for the backup goes through the check every start does: started where its
/// network is there, and left and said, never taken away, where that went meanwhile.
#[tokio::test]
async fn a_container_the_stack_does_not_hold_is_started_again_only_where_its_network_is_there() {
    let network = "lemonfiber_old";
    for (name, held, started) in [
        ("there", &[("lemonfiber", "old")][..], true),
        ("gone", &[][..], false),
    ] {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let mut ctx = machine(&runner);
        let Ok(manifest) = crate::test_support::stack().manifest() else {
            unreachable!("the carried stack has a manifest");
        };
        let networks = lemonfiber_fixtures::networked::Networked::holding(held);
        networks.starting_on("id-orphan", network);
        ctx.seams.networks = networks;
        let parked = parked(&ctx, &manifest).await;
        ctx.seams.engine = Arc::new(Reporting::holding(
            &["orphan"],
            Lifecycle::Exited,
            Health::None,
        ));

        let down = unparked(&ctx, &parked).await;

        let ran = asked(&runner);
        let verbs: Vec<&str> = ran
            .iter()
            .filter_map(|argv| argv.first().map(String::as_str))
            .collect();
        let expected: &[&str] = if started {
            &["stop", "start"]
        } else {
            &["stop"]
        };
        assert_eq!(verbs, expected, "{name}");
        let named: Vec<(&str, bool)> = down
            .iter()
            .map(|one| {
                (
                    one.step.as_str(),
                    one.why.contains("a network it was on is gone"),
                )
            })
            .collect();
        let orphan = (
            "starting orphan again, which the stack no longer holds",
            true,
        );
        let expected: &[(&str, bool)] = if started { &[] } else { &[orphan] };
        assert_eq!(named, expected, "{name}");
    }
}

/// One the engine would not stop is not held as stopped, so it is not started either, and
/// one it would not start again is said.
#[tokio::test]
async fn a_container_the_engine_would_not_stop_or_start_again_is_told_apart() {
    let willing = Arc::new(Recording::answering(Ok(spoke(""))));
    let unwilling = Arc::new(Recording::answering(Ok(refused("no"))));
    let ctx = machine(&unwilling);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    assert!(parked(&ctx, &manifest).await.is_empty());
    let held = parked(&machine(&willing), &manifest).await;
    let down = unparked(&ctx, &held).await;
    assert!(
        matches!(down.as_slice(), [one]
            if one.step.contains("orphan")
                && one.remedy.detail.as_deref().is_some_and(|run| run.ends_with("start id-orphan"))),
        "{down:?}"
    );
}

/// A backup refused beside one starts it again as it does the rest, and one that did not
/// start is named with what else is down.
#[tokio::test]
async fn a_refused_backup_starts_the_container_the_stack_does_not_hold_again() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine(&runner);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    let problem = not_captured(&ctx, &manifest, &["orphan"]).await;

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(crate::error::codes::update::BACKUP_NOT_MADE)
    );
    assert!(
        problem
            .and_then(|one| one.cause)
            .and_then(|cause| cause.detail)
            .is_some_and(|detail| detail.contains("caddy")),
        "the backup says what still runs"
    );
    assert_eq!(
        asked(&runner).last(),
        Some(&vec!["start".to_owned(), "id-orphan".to_owned()])
    );
}

/// What ran before and does not run after a refused backup is named, whatever kept it down.
#[tokio::test]
async fn a_refused_backup_names_what_does_not_run_again() {
    let runner = Arc::new(Recording::answering(Err(Failure::NotFound {
        program: "docker".to_owned(),
    })));
    let heard = Arc::new(Heard::default());
    let ctx = machine(&runner).with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    let problem = not_captured(&ctx, &manifest, &["caddy", "gone"]).await;

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(crate::error::codes::update::CAPTURE_LEFT_IT_DOWN)
    );
    assert!(
        problem.is_some_and(|one| one.summary.ends_with(": gone")),
        "only what does not run is named"
    );
    assert!(!heard.said().is_empty(), "the refused start is said");
}

/// What the update stopped is not started again over a drive that went meanwhile.
#[tokio::test]
async fn a_container_the_stack_does_not_hold_stays_stopped_while_the_drive_is_gone() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = machine(&runner);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };
    let held = parked(&ctx, &manifest).await;
    crate::test_support::drive_gone(&mut ctx);

    let down = unparked(&ctx, &held).await;

    assert!(
        !asked(&runner).iter().flatten().any(|word| word == "start"),
        "{:?}",
        asked(&runner)
    );
    assert!(
        matches!(down.as_slice(), [one]
            if one.why.contains("is left stopped: ") && one.why.contains("/Volumes/media")),
        "{down:?}"
    );
}

/// A refused backup is the answer: the stack is started again, and what stayed down apart from
/// it is said.
#[tokio::test]
async fn a_refused_backup_starts_the_stack_again_and_says_what_the_engine_would_not_start() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))).but("start", refused("no")));
    let heard = Arc::new(Heard::default());
    let mut ctx = machine(&runner)
        .with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>)
        .with_patience(std::time::Duration::ZERO);
    let dir = lemonfiber_fixtures::scratch::Scratch::new("resting-refused-backup");
    let (config, data) = (dir.join("config"), dir.join("data").join("media"));
    for one in [&config, &data] {
        assert!(std::fs::create_dir_all(one).is_ok());
    }
    let env = config.join(".env");
    assert!(std::fs::write(&env, format!("DATA_ROOT={}\n", data.display())).is_ok());
    ctx.settings.env_file = Some(env);
    ctx.settings.stack_dir = Some(dir.join("data").join("stack"));
    ctx.settings.data_root = Some(data);
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };

    let problem = not_captured(&ctx, &manifest, &["caddy", "orphan"]).await;

    assert_eq!(
        problem.map(|one| one.code),
        Some(crate::error::codes::update::BACKUP_NOT_MADE)
    );
    assert!(runner.ran("up"), "{:?}", runner.seen());
    let said = heard.said();
    assert!(
        matches!(said.as_slice(), [one]
            if one.starts_with("starting orphan again, which the stack no longer holds: ")
                && one.contains("would not start it again")),
        "{said:?}"
    );
}

/// One started again over a drive that goes meanwhile is said to be left stopped, with why.
#[tokio::test(start_paused = true)]
async fn a_container_whose_drive_goes_as_it_starts_again_is_said_to_be_left_stopped() {
    let mut ctx = machine(&Arc::new(Recording::answering(Ok(spoke("")))));
    let Ok(manifest) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };
    let held = parked(&ctx, &manifest).await;
    let runner = crate::test_support::drive_going(&mut ctx, "start");

    let down = unparked(&ctx, &held).await;

    assert!(asked(&runner).iter().flatten().any(|word| word == "start"));
    assert!(
        matches!(down.as_slice(), [one] if one.why.contains("is left stopped: ")
            && one.why.contains("went away while services were starting")),
        "{down:?}"
    );
}
