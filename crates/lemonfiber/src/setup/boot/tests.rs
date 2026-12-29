use super::{
    afterwards, condition, found, gating, left, preflight, start, unstarted, wire, STARTER_FORM,
};
use crate::exit::{shown, success};
use lemonfiber_core::app::{dispatch, Command, Outcome};
use lemonfiber_core::config::Protocols;
use lemonfiber_core::docker::Condition;
use lemonfiber_core::doctor::{autostart, Category, Finding, Overall, Verdict};
use lemonfiber_core::model::Unstopped;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::seed::{Assessment, Report, Severity, State, Wiring};
use lemonfiber_core::stack::Source;
use lemonfiber_error::Remedy;
use lemonfiber_fixtures::support::Reporting;

use crate::setup::tests::{ctx, engine_quiet, working_ctx, Scripted};

#[tokio::test(start_paused = true)]
async fn an_environment_that_cannot_work_stops_setup_before_a_question() {
    // Nothing setup does works without a container engine, so it is checked
    // before the first question rather than after eleven answers.
    assert!(preflight(&ctx()).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn a_stack_that_cannot_be_read_stops_setup_with_its_own_words() {
    // The checks need the stack before any of them can run, so a stack that
    // will not read is reported as itself rather than as a failed environment.
    let mut ctx = working_ctx();
    ctx.stack = Source::External(std::path::Path::new("/lemonfiber-not-a-real-stack"));
    assert!(preflight(&ctx).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn an_environment_that_works_passes_without_a_word() {
    assert!(preflight(&working_ctx()).await.is_ok());
}

/// Autostart it could not confirm does not stop somebody setting up.
///
/// The check that answers it is in this very family and answers
/// `enabled-unverified` wherever Docker Desktop's own setting cannot be read —
/// which is most machines, and says nothing about whether this one can run the
/// stack today. An undetermined finding stops setup, so left in this would have
/// meant that anybody who had answered yes to starting on boot could not run
/// setup a second time.
#[test]
fn a_prerequisite_nobody_could_confirm_does_not_stop_setup() {
    let unverified = Finding::in_category(
        Category::Environment,
        autostart::CHECK,
        "The stack comes back after a restart",
        Verdict::Unverified {
            reason: "enabled-unverified".to_owned(),
            remedy: Remedy::new("Open Docker Desktop"),
        },
    );
    let engine = Finding::in_category(
        Category::Environment,
        "environment.engine",
        "Docker engine",
        Verdict::Pass { note: None },
    );

    let kept = gating(vec![engine, unverified]);

    assert_eq!(kept.len(), 1, "the autostart finding is the one dropped");
    assert_eq!(Overall::of(&kept), Overall::Healthy, "so setup goes on");
}

#[tokio::test(start_paused = true)]
async fn a_pull_that_failed_stops_before_starting_against_images_that_never_came() {
    // Starting against images that never arrived is worse than not starting.
    let code = start(&ctx(), &Scripted::saying(false, &[]), false).await;
    assert_ne!(shown(code), success());
}

/// A stack with no services of its own — enough for a real `up` to run and
/// settle, without the fifteen containers the shipped one would wait on.
static QUIET: lemonfiber_core::stack::Carried = lemonfiber_core::stack::Carried {
    manifest: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/quiet-stack.toml"
    )),
    files: &QUIET_FILES,
};

/// What [`QUIET`] writes beside its manifest.
static QUIET_FILES: include_dir::Dir<'_> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/quiet-stack");

/// [`QUIET`] with one service, which connects to no other.
static SERVED: lemonfiber_core::stack::Carried = lemonfiber_core::stack::Carried {
    manifest: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/served-stack.toml"
    )),
    files: &QUIET_FILES,
};

/// An answer that is not a diagnosis found nothing, which leaves the environment
/// undetermined, and an undetermined environment stops setup.
#[test]
fn an_answer_that_is_no_diagnosis_leaves_the_environment_undetermined() {
    let read = Outcome::Logs(lemonfiber_core::app::LogsReport { lines: 0 });
    assert_eq!(Overall::of(&gating(found(read))), Overall::Unknown);
}

#[test]
fn only_a_lifecycle_says_what_the_stack_settled_to() {
    // Asked of whatever `up` handed back: anything that is not a lifecycle report has
    // no condition to read, and offering a walk over one would be a guess.
    let report = lemonfiber_core::model::VersionReport {
        binary: "0".to_owned(),
        supported_schema: Vec::new(),
        stack: String::new(),
        compose: None,
        attestation_status: None,
        changelog: lemonfiber_core::changelog::Notes::unread(),
    };
    assert_eq!(condition(&Outcome::Version(report)), None);
}

#[tokio::test(start_paused = true)]
async fn a_first_run_ends_by_saying_what_to_send_the_people_who_live_here() {
    // The whole of what setup adds once the stack is up, read back as one value:
    // the cost this stack was decided at, and then the address, which is the
    // question setup is about to be asked and the one nothing above it answers.
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(engine_quiet());
    ctx.settings.protocols = Protocols::both();

    let said = afterwards(&ctx).await.join("\n");

    assert!(said.contains("No port is forwarded"), "{said}");
    assert!(said.contains("front door"), "{said}");
    let cost = said.find("No port is forwarded");
    let door = said.find("front door");
    assert!(
        cost.is_some_and(|cost| door.is_some_and(|door| door > cost)),
        "the address is the last thing on the screen: {said}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_stack_that_came_up_reports_how_it_settled() {
    // The far end of a first run: images down, stack up, and how it settled put
    // on screen. It needs somewhere to write the stack Docker reads and an
    // engine that answers, which is what an applied setup leaves behind.
    let stack_dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("boot-started");
    let stack_dir = stack_dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&stack_dir);
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(engine_quiet());
    ctx.stack = Source::Embedded(&QUIET);
    ctx.settings.protocols = Protocols::both();
    ctx.settings.stack_dir = Some(stack_dir.clone());

    let code = start(&ctx, &Scripted::saying(false, &[]), false).await;

    assert_eq!(
        shown(code),
        success(),
        "a stack that came up is not reported as a failure"
    );
    let _ = std::fs::remove_dir_all(&stack_dir);
}

/// A stack that came up with nothing left to connect ends setup as the start ended, with the
/// first-content offer made last.
#[tokio::test(start_paused = true)]
async fn a_stack_that_came_up_with_nothing_to_connect_ends_setup_finished() {
    let stack_dir = lemonfiber_fixtures::scratch::Scratch::named("boot-served");
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(Reporting::holding(
        &["sonarr"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx.stack = Source::Embedded(&SERVED);
    ctx.settings.protocols = Protocols::both();
    ctx.settings.stack_dir = Some(stack_dir.to_path_buf());

    let code = start(&ctx, &Scripted::saying(false, &[]), false).await;

    assert_eq!(shown(code), success());
}

/// A machine whose settings are saved beneath `kept` and that has never run a part.
fn never_ran(kept: &std::path::Path) -> lemonfiber_core::app::Ctx {
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(engine_quiet());
    ctx.settings.protocols = Protocols::both();
    ctx.settings.env_file = Some(kept.join("config").join(".env"));
    ctx.settings.stack_dir = Some(kept.join("data").join("stack"));
    ctx
}

/// The start setup makes, answering no install, as `up` answers it.
async fn unanswered(ctx: &lemonfiber_core::app::Ctx) -> Option<Outcome> {
    let up = Command::Up {
        forms: vec![STARTER_FORM.to_owned()],
        offer: None,
    };
    dispatch(up, ctx).await.ok()
}

/// Setup with nobody to say yes, one whose output is parsed and one answered no each start
/// nothing and end as `up` does.
#[tokio::test(start_paused = true)]
async fn a_first_start_nobody_agrees_to_ends_as_up_does() {
    let kept = lemonfiber_fixtures::scratch::Scratch::named("boot-unagreed");
    let ctx = never_ran(&kept);
    let up = unanswered(&ctx)
        .await
        .map(|outcome| shown(crate::exit::settled(&outcome)));
    assert!(up.as_ref().is_some_and(|up| *up != success()), "{up:?}");

    for (surface, parsed) in [
        (Scripted::saying(false, &[]), false),
        (Scripted::saying(false, &[]), true),
        (Scripted::saying(true, &["yes"]), true),
        (Scripted::saying(true, &["no"]), false),
    ] {
        let code = start(&ctx, &surface, parsed).await;
        assert_eq!(Some(shown(code)), up);
    }
}

/// What setup says then: the settings are saved, nothing runs, and the whole command that
/// goes on, with the offer and each approval it asks for.
#[tokio::test(start_paused = true)]
async fn a_first_start_nobody_agrees_to_names_the_whole_command_that_goes_on() {
    let kept = lemonfiber_fixtures::scratch::Scratch::named("boot-way-on");
    let ctx = never_ran(&kept);
    let outcome = unanswered(&ctx).await;
    let Some(Outcome::Lifecycle(report)) = &outcome else {
        assert!(outcome.is_some(), "the start answers with its report");
        return;
    };
    let said = outcome
        .as_ref()
        .and_then(unstarted)
        .map(|lines| lines.text())
        .unwrap_or_default();

    assert!(
        said.contains("Your settings are saved, and nothing runs yet"),
        "{said}"
    );
    let offer = report.offer.as_deref().unwrap_or("no offer");
    let up = format!("  lemonfiber up {STARTER_FORM} --offer {offer}");
    let command = said.lines().find(|line| line.starts_with(&up));
    assert!(command.is_some(), "{said}");
    for approval in report.installing.iter().flat_map(|one| &one.approvals) {
        let approve = format!(
            " --approve {}",
            lemonfiber_platform::shell::here(&[approval])
        );
        assert!(
            command.is_some_and(|line| line.contains(&approve)),
            "{said}"
        );
    }
    assert!(said.ends_with("  lemonfiber seed"), "{said}");
}

/// A stack that came up says nothing of an install to agree to, nor does any other answer.
#[test]
fn only_a_start_nobody_agreed_to_names_the_way_on() {
    let logs = Outcome::Logs(lemonfiber_core::app::LogsReport { lines: 0 });
    assert_eq!(unstarted(&logs), None);
}

/// A run whose output is parsed ends as the wiring did, as any other does.
#[tokio::test(start_paused = true)]
async fn a_parsed_setup_whose_stack_came_up_ends_as_its_wiring_did() {
    let stack_dir = lemonfiber_fixtures::scratch::Scratch::named("boot-parsed");
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(Reporting::holding(
        &["sonarr"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx.stack = Source::Embedded(&SERVED);
    ctx.settings.protocols = Protocols::both();
    ctx.settings.stack_dir = Some(stack_dir.to_path_buf());

    let code = start(&ctx, &Scripted::saying(true, &[]), true).await;

    assert_eq!(shown(code), success());
}

/// A start refused after the images came down is reported as the refusal it is.
#[tokio::test(start_paused = true)]
async fn a_start_refused_after_the_pull_is_reported_rather_than_settled() {
    let stack_dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("boot-refused");
    let stack_dir = stack_dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&stack_dir);
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(engine_quiet());
    ctx.stack = Source::Embedded(&QUIET);
    ctx.settings.stack_dir = Some(stack_dir.clone());
    ctx.settings.container = Some("lemonfiber-in-a-box".to_owned());
    let ctx = ctx.with_locations(lemonfiber_fixtures::located::Located::running(
        "another",
        &[],
    ));

    let code = start(&ctx, &Scripted::saying(false, &[]), false).await;

    assert_ne!(shown(code), success(), "a refused start is not a success");
    let _ = std::fs::remove_dir_all(&stack_dir);
}

/// Nothing is dispatched for a stack with nothing running: a context whose stack cannot
/// even be read would refuse a seed, and it is never asked. The exit stays the start's.
#[tokio::test(start_paused = true)]
async fn a_stack_that_did_not_come_up_is_not_wired() {
    for came in [None, Some(Condition::Inactive)] {
        let unfinished = wire(&ctx(), came, false).await;
        assert!(unfinished.is_some_and(|one| {
            one.ended.is_none() && one.said.contains("nothing came up") && names_seed(&one.said)
        }));
    }
}

/// Whether `said` names the command that finishes the wiring.
fn names_seed(said: &str) -> bool {
    said.contains("`lemonfiber seed`")
}

#[tokio::test(start_paused = true)]
async fn a_stack_wired_in_full_leaves_nothing_to_finish() {
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(engine_quiet());
    ctx.stack = Source::Embedded(&QUIET);
    let unfinished = wire(&ctx, Some(Condition::Active), false).await;
    assert!(unfinished.is_none(), "{unfinished:?}");
}

/// Services that do not answer are left unconnected: setup ends as the wiring did, naming the
/// command that finishes it.
#[tokio::test(start_paused = true)]
async fn a_stack_whose_services_do_not_answer_leaves_connections_to_finish() {
    let kept = lemonfiber_fixtures::scratch::Scratch::named("boot-unanswered");
    let mut ctx = working_ctx();
    ctx.seams.engine = std::sync::Arc::new(engine_quiet());
    ctx.settings.env_file = Some(kept.join("config").join(".env"));
    ctx.settings.stack_dir = Some(kept.join("data").join("stack"));
    lemonfiber_testing::adapted::parts_recorded(&ctx);

    let unfinished = wire(&ctx, Some(Condition::Active), false).await;

    assert!(unfinished.is_some_and(|one| {
        one.ended.is_some_and(|ended| shown(ended) != success())
            && one.said.contains("not connected yet")
            && names_seed(&one.said)
    }));
}

/// A stack whose manifest cannot be read refuses the seed before it connects anything, and
/// setup ends as that refusal does.
#[tokio::test(start_paused = true)]
async fn a_seed_that_is_refused_ends_setup_unfinished() {
    let mut ctx = working_ctx();
    ctx.stack = Source::External(std::path::Path::new("/lemonfiber/no/such/stack"));
    let unfinished = wire(&ctx, Some(Condition::Partial), true).await;
    assert!(unfinished.is_some_and(|one| {
        one.ended.is_some_and(|ended| shown(ended) != success()) && names_seed(&one.said)
    }));
}

/// What a wiring that came to `states`, one connection each, leaves to be done.
fn left_by(states: Vec<State>, unstopped: Vec<Unstopped>) -> Option<String> {
    left(&Outcome::Seed(Report {
        wirings: states
            .into_iter()
            .zip(["first", "second"])
            .map(|(state, name)| Wiring {
                connection: name.to_owned(),
                state,
                severity: Severity::Informational,
            })
            .collect(),
        assessment: Assessment::Assessed,
        rehearsed: false,
        stopped: Vec::new(),
        unstopped,
    }))
}

#[test]
fn each_connection_left_is_named_with_the_command_that_makes_it() {
    let skipped = State::Skipped {
        reason: "not answering".to_owned(),
    };
    let said = left_by(vec![State::Wired, skipped], Vec::new()).unwrap_or_default();
    assert!(said.contains("not connected yet: second."), "{said}");
    assert!(said.contains(". Run `lemonfiber seed`"), "{said}");
}

#[test]
fn a_connection_only_the_operator_can_settle_is_asked_for_first() {
    let refused = State::Refused {
        reason: "yours".to_owned(),
    };
    let said = left_by(vec![refused], Vec::new()).unwrap_or_default();
    assert!(said.contains("Settle what is refused"), "{said}");
    assert!(names_seed(&said), "{said}");
}

#[test]
fn a_service_left_running_unclaimed_is_named() {
    let running = Unstopped {
        service: "gate".to_owned(),
        because: "the engine did not answer".to_owned(),
    };
    let said = left_by(vec![State::Wired], vec![running]).unwrap_or_default();
    assert!(said.contains("still running unclaimed: gate"), "{said}");
}

#[test]
fn a_wiring_that_left_nothing_says_nothing() {
    assert_eq!(left_by(vec![State::Wired], Vec::new()), None);
    let logs = Outcome::Logs(lemonfiber_core::app::LogsReport { lines: 0 });
    assert_eq!(left(&logs), None);
}
