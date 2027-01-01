//! What the doctor says of whether the stack's services reach the core.

use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::{Question, Reporting};

use super::{CHECK, ListeningCheck};
use crate::app::Ctx;
use crate::doctor::{Category, Check as _, Verdict};
use crate::error::codes::serve::CORE_UNREACHED;
use crate::listener::tests::{closed_to_fences, wanting};
use crate::listener::{Served, served};
use crate::ports::docker::{Health, Lifecycle};

const IMAGE: &str = "ghcr.io/lemonfiber/fence@sha256:9e1d";

/// A machine an act serves the listener on, whose engine runs `services`, and what serves it.
async fn serving(named: &str, services: &[&str]) -> (Ctx, Option<Served>) {
    let mut ctx = wanting(named).await;
    ctx.seams.engine = Arc::new(Reporting::holding(
        services,
        Lifecycle::Running,
        Health::Healthy,
    ));
    let served = served(&ctx).await.ok();
    assert!(served.is_some());
    (ctx, served)
}

/// What the check says where the fence image answers each run with `program`.
async fn said(ctx: &Ctx, program: Arc<Proving>, given: &[&str]) -> Verdict {
    let ctx = ctx.clone().with_program(program);
    let given = given.iter().map(|one| (*one).to_owned()).collect();
    let check = ListeningCheck::new(ctx, Some(IMAGE), given);
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    check
        .run()
        .await
        .pop()
        .map_or(Verdict::Pass { note: None }, |finding| finding.verdict)
}

#[tokio::test]
async fn a_stack_whose_services_reach_nothing_of_the_core_is_not_asked() {
    let ctx = crate::test_support::a_context().build();
    assert!(matches!(
        said(&ctx, Proving::unreachable(), &[]).await,
        Verdict::Skipped { .. }
    ));
}

#[tokio::test]
async fn a_listener_that_does_not_answer_is_said_with_the_command_that_has_it_served() {
    let ctx = wanting("doctor-silent").await;
    let verdict = said(&ctx, Proving::exiting(0, "reached\n"), &["drawer"]).await;
    let Verdict::Warn(problem) = verdict else {
        unreachable!("{verdict:?}")
    };
    assert_eq!(problem.code, CORE_UNREACHED);
    assert!(
        problem
            .summary
            .contains("lemonfiber hosting install metrics")
    );
}

/// Each service is asked in the network it runs in: its fence's where it runs behind one.
#[tokio::test]
async fn each_service_given_the_address_is_asked_from_inside_the_network_it_runs_in() {
    let (ctx, _served) = serving("doctor-inside", &["curator", "drawer", "drawer-fence"]).await;
    let program = Proving::exiting(0, "reached\n");
    let verdict = said(
        &ctx,
        Arc::clone(&program),
        &["drawer", "curator", "stopped"],
    )
    .await;
    assert!(matches!(verdict, Verdict::Pass { .. }), "{verdict:?}");
    let asked = program.asked();
    assert_eq!(asked.len(), 2);
    assert!(
        asked.iter().any(|run| run.network
            == crate::ports::program::Joined::Namespace("id-drawer-fence".to_owned()))
    );

    let unreached = said(&ctx, Proving::exiting(1, "unreached why\n"), &["drawer"]).await;
    assert!(
        matches!(&unreached, Verdict::Warn(problem) if problem.summary.contains("drawer (unreached why)")),
        "{unreached:?}"
    );
    closed_to_fences(&ctx, "no network gives itself that");
    let closed = said(&ctx, Proving::exiting(1, "unreached why\n"), &["drawer"]).await;
    assert!(
        matches!(&closed, Verdict::Warn(problem)
            if problem.summary.contains("No fence is opened to it: no network gives itself that")),
        "{closed:?}"
    );
    let unasked = said(&ctx, Proving::unreachable(), &["drawer"]).await;
    assert!(matches!(unasked, Verdict::Unverified { .. }), "{unasked:?}");
}

#[tokio::test]
async fn an_engine_that_does_not_say_what_runs_leaves_it_unknown() {
    let (mut ctx, _served) = serving("doctor-unlisted", &["drawer"]).await;
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["drawer"], Lifecycle::Running, Health::Healthy)
            .refusing(&[Question::List]),
    );
    let verdict = said(&ctx, Proving::exiting(0, "reached\n"), &["drawer"]).await;
    assert!(matches!(verdict, Verdict::Unverified { .. }), "{verdict:?}");
}
