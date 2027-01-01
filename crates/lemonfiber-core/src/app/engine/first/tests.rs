use std::sync::Arc;

use lemonfiber_fixtures::support::{Recording, Reporting};

use super::super::recreated::Containers;
use super::{carried, halted_alone, ran, refused, started};
use crate::app::Ctx;
use crate::error::codes::life::{UNCLAIMED_RUNNING, UNCLAIMED_STOPPED};
use crate::error::{Problem, Reason, Remedy};
use crate::model::{FirstStart, Unchecked, Unclaimed, Unstopped};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::Output;

/// A first start that could not claim `service` through `adapter`, for `why`.
fn unclaimed(service: &str, adapter: &str, why: &str) -> FirstStart {
    FirstStart {
        unclaimed: vec![Unclaimed {
            service: service.to_owned(),
            adapter: Some(adapter.to_owned()),
            why: why.to_owned().into(),
        }],
        ..FirstStart::default()
    }
}

#[test]
fn a_first_start_that_claimed_everything_it_started_refuses_nothing() {
    assert!(refused(&FirstStart::default()).is_ok());
}

#[test]
fn a_part_left_unclaimed_refuses_naming_it_its_adapter_and_why() {
    let problem = refused(&unclaimed(
        "trackarr",
        "trackarr-adapter",
        "nobody holds it",
    ))
    .err();

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert_eq!(
        problem.as_ref().map(|one| one.summary.as_str()),
        Some("trackarr could not be claimed when it started, so it was stopped again")
    );
    assert_eq!(
        problem.and_then(|one| one.detail),
        Some("trackarr, claimed through trackarr-adapter: nobody holds it".to_owned())
    );
}

#[test]
fn a_refusal_names_beside_what_it_could_not_claim_each_part_it_could_not_check() {
    let first = FirstStart {
        unchecked: vec![Unchecked {
            service: "plex".to_owned(),
            adapter: "plex-adapter".to_owned(),
            why: "it did not answer".into(),
        }],
        ..unclaimed("trackarr", "trackarr-adapter", "nobody holds it")
    };

    let problem = refused(&first).err();

    assert_eq!(
        problem.and_then(|one| one.detail),
        Some(
            "trackarr, claimed through trackarr-adapter: nobody holds it; who holds plex, \
             asked through plex-adapter, could not be checked, so it was left running: it did \
             not answer"
                .to_owned()
        )
    );
}

/// **A refusal says why a part was left in lemonfiber's words, and the lines it quotes to the
/// operator alone.**
#[test]
fn a_refusal_keeps_the_lines_it_quotes_apart_from_why() {
    let quoting = |why: &str| Reason::quoting(why, vec!["a line it wrote".to_owned()]);
    let mut first = unclaimed("trackarr", "trackarr-adapter", "");
    for one in &mut first.unclaimed {
        one.why = quoting("it did not come up");
    }
    first.unchecked = vec![Unchecked {
        service: "plex".to_owned(),
        adapter: "plex-adapter".to_owned(),
        why: quoting("it did not answer"),
    }];

    let problem = refused(&first)
        .err()
        .unwrap_or_else(|| unreachable!("a part was left unclaimed"));

    let told = problem.detail_to_the_operator().unwrap_or_default();
    assert!(
        told.ends_with("\ntrackarr: a line it wrote\nplex: a line it wrote"),
        "{told}"
    );
    assert_eq!(problem.for_a_key().detail_to_the_operator(), problem.detail);
    assert!(
        problem
            .detail
            .is_some_and(|why| why.contains("it did not come up") && !why.contains("a line"))
    );
}

#[test]
fn a_part_left_unclaimed_that_could_not_be_stopped_is_refused_as_still_running() {
    let mut first = unclaimed("trackarr", "trackarr-adapter", "nobody holds it");
    first.unstopped = vec![Unstopped {
        service: "trackarr".to_owned(),
        because: "the engine is gone".to_owned(),
    }];

    let problem = refused(&first).err();

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(UNCLAIMED_RUNNING)
    );
    assert_eq!(
        problem.as_ref().map(|one| one.summary.as_str()),
        Some("trackarr could not be claimed when it started, and is still running")
    );
    let detail = problem.and_then(|one| one.detail);
    assert_eq!(
        detail,
        Some(
            "trackarr, claimed through trackarr-adapter: nobody holds it; trackarr is still \
             running, though it was to be stopped again: the engine is gone"
                .to_owned()
        )
    );
}

#[test]
fn a_start_that_stopped_every_part_it_could_not_claim_refuses_as_stopped_whatever_a_proof_left() {
    let mut first = unclaimed("trackarr", "trackarr-adapter", "nobody holds it");
    first.unstopped = vec![Unstopped {
        service: "sonarr-adapter".to_owned(),
        because: "the engine is gone".to_owned(),
    }];

    let problem = refused(&first).err();

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert_eq!(
        problem.map(|one| one.summary),
        Some("trackarr could not be claimed when it started, so it was stopped again".to_owned())
    );
}

/// A context whose record of what is installed cannot be read, beside `env`, the engine
/// running trackarr, its runner recording every command and answering each with `status`.
fn unreadable_answering(env: &std::path::Path, status: i32) -> (Ctx, Arc<Recording>) {
    unreadable_with(
        env,
        Ok(Output {
            status: Some(status),
            stdout: String::new(),
            stderr: "it would not".to_owned(),
        }),
    )
}

/// As [`unreadable_answering`], its runner answering every command with `answer`.
fn unreadable_with(
    env: &std::path::Path,
    answer: Result<Output, crate::ports::process::Failure>,
) -> (Ctx, Arc<Recording>) {
    assert!(std::fs::create_dir_all(env.with_file_name(crate::config::paths::PLUGINS)).is_ok());
    let runner = Arc::new(Recording::answering(answer));
    let ctx = crate::test_support::a_context()
        .runner(runner.clone())
        .engine(Arc::new(Reporting::holding(
            &["trackarr"],
            Lifecycle::Running,
            Health::None,
        )))
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .build();
    (ctx, runner)
}

/// As [`unreadable_answering`], every command succeeding.
fn unreadable(env: &std::path::Path) -> (Ctx, Arc<Recording>) {
    unreadable_answering(env, 0)
}

/// Whether a stop ran on the engine and `first` names nothing still running.
fn stopped_it(first: &FirstStart, runner: &Recording) -> bool {
    runner.ran("stop") && first.unstopped.is_empty()
}

#[tokio::test(start_paused = true)]
async fn a_start_that_cannot_read_what_is_held_back_takes_what_it_started_as_unclaimed() {
    let env = crate::test_support::env_without_password("first-unread-held");
    let (ctx, runner) = unreadable(&env);

    let first = started(&ctx, &Containers::default(), &["trackarr".to_owned()]).await;

    assert_eq!(
        first
            .unclaimed
            .iter()
            .map(|one| (one.service.as_str(), one.adapter.as_deref()))
            .collect::<Vec<_>>(),
        vec![("trackarr", None)]
    );
    assert!(first.unclaimed.iter().all(|one| {
        one.why
            .why()
            .starts_with("whether it is held back could not be read: ")
    }));
    assert!(stopped_it(&first, &runner), "{first:?} {:?}", runner.seen());
    assert!(refused(&first).is_err());
}

#[tokio::test(start_paused = true)]
async fn a_claim_that_cannot_read_what_is_installed_takes_each_part_as_unclaimed() {
    let env = crate::test_support::env_without_password("first-unread-installed");
    let (ctx, runner) = unreadable(&env);

    let first = ran(&ctx, (&["trackarr".to_owned()], &[])).await;

    assert_eq!(first.unclaimed.len(), 1, "{first:?}");
    assert!(first.unclaimed.iter().all(|one| {
        one.adapter.is_none()
            && one
                .why
                .why()
                .starts_with("who holds it could not be asked: ")
    }));
    assert!(stopped_it(&first, &runner), "{first:?} {:?}", runner.seen());
}

#[tokio::test(start_paused = true)]
async fn a_part_stopped_without_the_project_is_stopped_by_its_container() {
    let env = crate::test_support::env_without_password("first-halted-alone");
    let (ctx, runner) = unreadable(&env);

    let halted = halted_alone(&ctx, &["trackarr".to_owned(), "gone".to_owned()]).await;

    assert_eq!(halted, Ok(vec!["trackarr".to_owned(), "gone".to_owned()]));
    assert!(
        runner.seen().contains(&vec![
            "docker".to_owned(),
            "stop".to_owned(),
            "id-trackarr".to_owned()
        ]),
        "{:?}",
        runner.seen()
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_no_stop_reached_is_named_still_running_and_never_said_stopped() {
    let env = crate::test_support::env_without_password("first-unstoppable");
    let (ctx, runner) = unreadable_answering(&env, 1);

    let first = started(&ctx, &Containers::default(), &["trackarr".to_owned()]).await;

    assert!(runner.ran("stop"), "{:?}", runner.seen());
    assert_eq!(
        first
            .unstopped
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        vec!["trackarr"]
    );
    let alone = "stopping its container alone failed too: the container engine would not stop \
                 it: it would not";
    assert!(
        first
            .unstopped
            .iter()
            .all(|one| one.because.contains(alone)),
        "{first:?}"
    );
    assert_eq!(
        refused(&first).err().map(|problem| problem.summary),
        Some("trackarr could not be claimed when it started, and is still running".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_that_cannot_read_what_is_held_back_says_so_and_stops_nothing() {
    let env = crate::test_support::env_without_password("first-rehearsed-live");
    let (ctx, runner) = unreadable(&env);

    let first = super::rehearsed(&ctx, &["trackarr".to_owned()]).await;

    assert!(first.unclaimed.is_empty(), "{first:?}");
    assert!(first.unasked.is_some());
    assert!(!runner.ran("stop"));
}

/// A problem a start ended on before it settled.
fn fell_over() -> Box<Problem> {
    Box::new(
        Problem::new(
            crate::error::codes::life::NEVER_SETTLED,
            "the start fell over",
            "It fell over.",
            Remedy::new("Start it again"),
        )
        .with_detail("it fell over"),
    )
}

#[test]
fn a_start_that_ended_before_it_settled_refuses_for_each_part_it_stopped_unclaimed() {
    let first = unclaimed("trackarr", "trackarr-adapter", "nobody holds it");

    let refused = carried(fell_over(), &first);

    assert_eq!(refused.code, UNCLAIMED_STOPPED);
    assert_eq!(
        refused.detail,
        Some(
            "trackarr, claimed through trackarr-adapter: nobody holds it; the start then ended \
             before it settled: the start fell over"
                .to_owned()
        )
    );
    assert_eq!(
        carried(fell_over(), &FirstStart::default()).detail,
        Some("it fell over".to_owned())
    );

    let mut running = first;
    running.unstopped = vec![Unstopped {
        service: "trackarr".to_owned(),
        because: "the engine is gone".to_owned(),
    }];
    assert_eq!(carried(fell_over(), &running).code, UNCLAIMED_RUNNING);
}

#[test]
fn a_start_that_ended_before_it_settled_says_what_it_left_running_and_left_unasked() {
    let first = FirstStart {
        stopped: vec!["sonarr".to_owned()],
        unstopped: vec![Unstopped {
            service: "radarr".to_owned(),
            because: "the engine is gone".to_owned(),
        }],
        unasked: Some("the record could not be read".to_owned()),
        ..FirstStart::default()
    };

    assert_eq!(
        carried(fell_over(), &first).detail,
        Some(
            "it fell over; sonarr was stopped again, since a proof owed it did not hold; radarr \
             is still running, though it was to be stopped again: the engine is gone; the \
             proofs owed what it started were not asked: the record could not be read"
                .to_owned()
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_start_over_a_stack_that_cannot_be_read_takes_what_it_started_as_unclaimed() {
    let env = crate::test_support::env_without_password("first-unread-stack");
    let (mut ctx, runner) = unreadable(&env);
    ctx.stack = crate::test_support::nowhere();

    let first = started(&ctx, &Containers::default(), &["trackarr".to_owned()]).await;

    assert!(
        first
            .unclaimed
            .iter()
            .all(|one| one.why.why().starts_with(
                "whether it is held back could not be read: the stack could not be read"
            )),
        "{first:?}"
    );
    assert_eq!(first.unclaimed.len(), 1);
    assert!(stopped_it(&first, &runner), "{first:?} {:?}", runner.seen());
}

#[tokio::test(start_paused = true)]
async fn a_part_with_no_container_the_engine_may_bring_up_is_stopped_by_nothing() {
    let env = crate::test_support::env_without_password("first-halted-nothing");
    let (ctx, runner) = unreadable(&env);

    assert_eq!(
        halted_alone(&ctx, &["gone".to_owned()]).await,
        Ok(vec!["gone".to_owned()])
    );
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
}

#[tokio::test(start_paused = true)]
async fn a_part_stopped_by_its_container_is_stopped_on_the_engine_named() {
    let env = crate::test_support::env_without_password("first-halted-there");
    let (mut ctx, runner) = unreadable(&env);
    ctx.settings.docker = crate::ports::docker::Target::at(
        "tcp://nas.local:2376",
        crate::ports::docker::Origin::Variable,
    );

    assert_eq!(
        halted_alone(&ctx, &["trackarr".to_owned()]).await,
        Ok(vec!["trackarr".to_owned()])
    );
    let seen = runner.seen();
    let stopped = seen.first().cloned().unwrap_or_default();
    assert_eq!(
        stopped.get(1).map(String::as_str),
        Some("--host"),
        "{seen:?}"
    );
    assert_eq!(
        stopped.last().map(String::as_str),
        Some("id-trackarr"),
        "{seen:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_on_an_engine_that_cannot_say_what_runs_or_cannot_be_run_is_not_stopped() {
    let env = crate::test_support::env_without_password("first-halted-unlisted");
    let (mut ctx, _) = unreadable(&env);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["trackarr"], Lifecycle::Running, Health::None)
            .refusing(&[lemonfiber_fixtures::support::Question::List]),
    );
    let unlisted = halted_alone(&ctx, &["trackarr".to_owned()]).await;
    assert!(
        unlisted
            .as_ref()
            .is_err_and(|why| why.starts_with("the container engine could not be asked what runs")),
        "{unlisted:?}"
    );

    let env = crate::test_support::env_without_password("first-halted-unrun");
    let (ctx, _) = unreadable_with(
        &env,
        Err(crate::ports::process::Failure::NotFound {
            program: "docker".to_owned(),
        }),
    );
    assert!(halted_alone(&ctx, &["trackarr".to_owned()]).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn where_what_is_installed_cannot_be_read_the_wait_reads_the_stack_as_a_seed_does() {
    let env = crate::test_support::env_without_password("first-every-filler");
    let (ctx, _) = unreadable(&env);
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the shipped stack reads")
    };
    let project = crate::app::project::directory(&ctx);

    let every = crate::app::engine::every_filler(&ctx, &manifest);
    let seeded = crate::app::targets::host_fillers(&ctx, &manifest, project.as_deref());

    let ids = |fillers: &crate::wiring::Fillers| {
        fillers
            .services()
            .map(|one| one.id.clone())
            .collect::<Vec<_>>()
    };
    assert!(!ids(&seeded).is_empty());
    assert_eq!(ids(&every), ids(&seeded));
}
