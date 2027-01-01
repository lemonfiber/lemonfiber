use std::sync::Arc;

use crate::doctor::Narrowing;
use crate::instant::Instant;

use super::{
    AlertAction, Allowance, Answer as Ruling, Asking, BandwidthAsked, Chosen, Command, Ctx,
    Decision, MigrateAction, Outcome, QualityAction, Removing, Setting, SetupAction, Waiting,
    dispatch, pull_progress,
};
use crate::config::Settings;
use crate::docker::{Condition, State as ServiceState};
use crate::doctor::Category;
use crate::migration::mode::Mode;
use crate::model::InvitationStanding;
use crate::model::VersionReport;
use crate::ports::docker::{Engine, Failure as EngineFailure, Health, Lifecycle, LogQuery};
use crate::ports::process::{Failure, Output, Progress};
use crate::ports::service::Invited as Recorded;
use crate::quality::Preset;
use crate::stack::Source;
use crate::test_support::{
    Recording, Reporting, Scripted, a_context, media, nowhere, refused, spoke,
};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::stack::LIBRARY;
use std::time::Duration;

fn ctx(scripted: Result<Output, Failure>) -> Ctx {
    a_context()
        .runner(Arc::new(Scripted(scripted)))
        .engine(Arc::new(Reporting::default()))
        .build()
}

/// The invitation an answer carries, if it carried one.
///
/// A named reader rather than a `matches!` spanning lines inside an assertion:
/// that shape leaves the gate a line it cannot see executed, and it reads worse
/// besides.
fn invited(made: &Result<Outcome, Box<super::Problem>>) -> Option<&crate::model::Invitation> {
    match made {
        Ok(Outcome::Invitation(report)) => Some(report),
        _ => None,
    }
}

/// The removal a dispatch answered with, where it answered with one.
///
/// Named for the same reason `invited` is: a `matches!` spanning lines inside an
/// assertion leaves the gate a line it cannot see executed.
fn removed(said: &Result<Outcome, Box<super::Problem>>) -> Option<&crate::model::HouseholdRemoval> {
    match said {
        Ok(Outcome::Removal(report)) => Some(report),
        _ => None,
    }
}

/// A scratch environment file holding the media server's recorded password.
fn recorded_admin(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let dir = lemonfiber_fixtures::scratch::Scratch::named(&format!("invite-{name}"));
    let _ = std::fs::create_dir_all(&dir);
    let env = dir.within(".env");
    let _ = crate::config::store::set(
        &env,
        crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
        "minted-earlier",
    );
    env
}

/// A media server holding `members`, recording `since` as when each invitation was made,
/// making account `9` for ana when asked to invite somebody, and taking every write.
fn holding(since: &[Recorded], members: &[crate::ports::service::Member]) -> Arc<Fake> {
    Fake::by_path_in_turn(answering(since, members))
}

/// The routes [`holding`] answers, for a test that adds the request service's.
fn answering(
    since: &[Recorded],
    members: &[crate::ports::service::Member],
) -> Vec<(&'static str, Vec<Answer>)> {
    media::household(members, &media::member("9", "ana", false), since)
}

/// The media server's record of account `id` being made at `at`.
fn made(id: &str, at: Instant) -> Vec<Recorded> {
    vec![Recorded {
        member: id.to_owned(),
        at: Some(at),
    }]
}

/// What the media server records of account `id` being made an hour ago, by the test clock.
fn made_lately(id: &str) -> Vec<Recorded> {
    made(id, a_context().build().hours_ago(1))
}

/// What the media server records of account `id` being made long before any window.
fn made_long_ago(id: &str) -> Vec<Recorded> {
    made(id, Instant::from_seconds(946_684_800))
}

/// Write down beside `env` that account `id` was offered at `at`, for two days.
fn wrote_down(env: &std::path::Path, id: &str, at: Instant) {
    let record = serde_json::json!({
        id: {"offered": at, "lapses": at.later(48 * 3_600), "made": true}
    });
    let _ = std::fs::write(
        env.with_file_name("invitations.json"),
        media::on_offer(&record),
    );
}

/// Write down beside `env` that account `id` was offered an hour ago, by the test clock.
fn offered_lately(env: &std::path::Path, id: &str) {
    wrote_down(env, id, a_context().build().hours_ago(1));
}

/// Write down beside `env` that account `id` was offered long before any window.
fn offered_long_ago(env: &std::path::Path, id: &str) {
    wrote_down(env, id, Instant::from_seconds(946_684_800));
}

/// A context over the shipped stack with its media server moved into its plugin, the env
/// file `env` and a household host, answering over `http`.
fn offered_at(env: &std::path::Path, http: Arc<Fake>) -> Ctx {
    media::inviting(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http),
    )
}

/// Whether `asked` went to the media server's `operation` of `identity.source`.
fn asked_to(asked: &crate::ports::http::Request, operation: &str) -> bool {
    asked.url.ends_with(media::identity(operation))
}

/// The identity operations that change the household.
const HOUSEHOLD_WRITES: [&str; 6] = [
    "invite",
    "claimable",
    "allow",
    "reset",
    "withdraw",
    "suspend",
];

/// What a version report looks like when the engine said `compose`.
///
/// Tests assert against the whole outcome rather than picking it apart. A
/// destructuring assertion needs a branch for the case that cannot happen,
/// and that branch is a line no test can ever cover.
fn reported(compose: Option<&str>) -> Outcome {
    Outcome::Version(VersionReport {
        binary: env!("CARGO_PKG_VERSION").to_owned(),
        supported_schema: vec![1],
        stack: crate::test_support::shipped_stack_version(),
        compose: compose.map(str::to_owned),
        attestation_status: crate::device_keys::attestation::status::taken(),
        changelog: crate::changelog::notes(env!("CARGO_PKG_VERSION")),
    })
}

/// A context that runs against the checked-out stack, in rehearsal.
fn rehearsing(protocols: crate::config::Protocols) -> Ctx {
    let settings = Settings {
        protocols,
        ..Settings::default()
    };
    a_context()
        .engine(Arc::new(Reporting::default()))
        .settings(settings)
        .build()
        .rehearsing()
}

fn report(outcome: Result<Outcome, Box<super::Problem>>) -> Option<crate::model::LifecycleReport> {
    outcome.ok().and_then(lifecycle)
}

/// The lifecycle report `outcome` is, where it is one.
fn lifecycle(outcome: Outcome) -> Option<crate::model::LifecycleReport> {
    let Outcome::Lifecycle(report) = outcome else {
        return None;
    };
    Some(*report)
}

fn config_scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::unmade(name).within(".env")
}

/// A real run against an engine reporting whatever the test put in it.
fn watching(engine: Reporting) -> Ctx {
    let settings = Settings {
        protocols: crate::config::Protocols::both(),
        ..Settings::default()
    };
    a_context()
        .engine(Arc::new(engine))
        .settings(settings)
        .build()
        // An HTTP port that answers nothing, so a diagnostic check reaching one — the
        // guide-source probe, a credential — resolves to unreachable rather than the
        // real network. Keeps the doctor tests self-contained and offline.
        .with_http(Fake::silent())
}

/// The status a survey produced, as pairs of service and state.
fn stated(outcome: Result<Outcome, Box<super::Problem>>) -> Option<Vec<(String, ServiceState)>> {
    let Ok(Outcome::Status(report)) = outcome else {
        return None;
    };
    Some(
        report
            .services
            .into_iter()
            .map(|service| (service.id, service.state))
            .collect(),
    )
}

#[tokio::test]
async fn a_context_can_be_told_how_long_to_wait() {
    let ctx = watching(Reporting::default()).with_patience(Duration::from_secs(7));
    assert_eq!(ctx.patience, Duration::from_secs(7));
}

#[tokio::test]
async fn the_engine_these_tests_use_answers_the_whole_port() {
    // Worth asserting rather than assuming. A fake that answers a method
    // more agreeably than a real engine would makes the path it shortcuts
    // untestable, which is how the log stream's own failure case went
    // missing until it was written down here.
    let engine = Reporting::absent();

    let ran = engine.exec("gluetun", &["true".to_owned()]).await;
    assert!(
        matches!(&ran, Err(EngineFailure::NoSuchContainer { name }) if name == "gluetun"),
        "{ran:?}"
    );

    let sampled = engine.stats("lemonfiber").await;
    assert_eq!(
        sampled.ok().map(|mut samples| samples.try_recv().is_err()),
        Some(true),
        "nothing is sampled, and the stream says so by ending"
    );
}

#[test]
fn a_rehearsing_context_changes_nothing_else() {
    let rehearsal = ctx(Ok(spoke(""))).rehearsing();
    assert!(rehearsal.dry_run);
}

mod configuring;
mod diagnosis;
mod invitation_refusals;
mod inviting;
mod kinds;
mod lifecycle;
#[cfg(unix)]
mod linking;
mod logs;
mod polling;
mod routing;
#[tokio::test]
async fn a_walkthrough_offer_is_the_walks_own_answer() {
    let ctx = crate::test_support::a_context().build();

    let direct = crate::walkthrough::run::worth_offering(&ctx).await.ok();
    let dispatched = super::dispatch(super::Command::WalkthroughOffer, &ctx)
        .await
        .ok();

    assert_eq!(dispatched, direct.map(super::Outcome::WalkthroughOffer));
}

mod settling;
mod status;
mod switching;
