//! The proofs an install owed a service it held back, asked by the act that starts it.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{Keyed, Reporting};
use lemonfiber_ports::process::{Failure, Output};

use super::changing::{asking, change, holding, running, Machine};
use crate::app::Entered;
use crate::model::Unstopped;
use crate::plugin::{Register, Verdict};
use crate::stack::compose::Action;

pub(super) const SECRET: &str = "answering:private-key";

const PLUGIN: &str = r#"
schema_version = 1

[plugin]
id          = "answering"
name        = "Answering"
version     = "1.0.0"
description = "Answers once it holds its key"
without_it  = "Nothing answers"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "answering"
name        = "Answering"
image       = "example.invalid/answering"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
port        = 18080
bind        = "lan"
criticality = "important"
config_path = "/config"

[service.env]
PRIVATE_KEY = { secret = "private-key" }
REGION      = { setting = "answering:region", default = "us", description = "Where it answers from." }

[[secret]]
id            = "private-key"
of            = "answering"
why           = "Opens what it answers"
recorded_with = "minted"

[[proof]]
id      = "answers"
title   = "it answers"
why     = "a service that does not answer is not one to keep running"
request = { method = "GET", path = "/health" }
expect  = { status = 200 }
"#;

/// A machine with the answering plugin installed, its one service held back for its key and
/// its proof owed, asked over HTTP answered with `status`.
pub(super) fn owing(name: &str, status: u16) -> Machine {
    let mut machine = holding(&format!("owing-{name}"), running(&["answering"]), PLUGIN);
    let record = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let mut register =
        crate::app::plugins::read(&machine.ctx).unwrap_or_else(|_| Register::empty());
    register.changing("answering", |one| one.owed = vec!["answers".to_owned()]);
    assert!(std::fs::write(
        &record,
        serde_json::to_string(&register).unwrap_or_default()
    )
    .is_ok());
    machine.ctx = machine
        .ctx
        .clone()
        .with_http(Fake::always(Answer::reply(status, "{}")));
    machine
}

/// The proofs the plugin still owes, as its record keeps them.
fn owed(machine: &Machine) -> Vec<String> {
    crate::app::plugins::read(&machine.ctx)
        .ok()
        .and_then(|register| register.installed().first().map(|one| one.owed.clone()))
        .unwrap_or_default()
}

/// What the entering of the key reported of the owed proofs: each with what it came to,
/// and what it stopped again.
async fn entered(machine: &Machine) -> Option<(Vec<(String, Option<Verdict>)>, Vec<String>)> {
    super::super::entering::entered(&machine.ctx, SECRET, &Entered::new("a-key".to_owned()))
        .await
        .ok()
        .and_then(|report| report.entered)
        .map(|one| {
            (
                one.proved
                    .into_iter()
                    .map(|proof| (proof.proof, proof.came_to))
                    .collect(),
                one.stopped,
            )
        })
}

/// The profile the project on disk writes the answering service under.
fn profile(machine: &Machine) -> Option<String> {
    let text = std::fs::read_to_string(&machine.document).unwrap_or_default();
    serde_norway::from_str::<serde_norway::Value>(&text)
        .ok()?
        .get("services")?
        .get("answering")?
        .get("profiles")?
        .get(0)?
        .as_str()
        .map(str::to_owned)
}

#[tokio::test]
async fn the_act_that_starts_a_held_back_service_asks_its_owed_proofs_and_pays_them() {
    let machine = owing("held", 200);
    assert_eq!(
        entered(&machine).await,
        Some((
            vec![("answers".to_owned(), Some(Verdict::Passed))],
            Vec::new()
        ))
    );
    assert!(owed(&machine).is_empty());
    assert!(!machine.runner.ran("stop"));
    assert_ne!(profile(&machine).as_deref(), Some(crate::project::WAITING));
}

/// The key given on `machine` while nothing of the stack runs, which starts nothing, and what
/// the next start of the service then asked and stopped again.
async fn started_later(
    machine: &mut Machine,
) -> Option<(Vec<(String, Option<Verdict>)>, Vec<String>)> {
    let runs = std::mem::replace(&mut machine.ctx.seams.engine, Arc::new(Reporting::absent()));
    let given =
        super::super::entering::entered(&machine.ctx, SECRET, &Entered::new("a-key".to_owned()))
            .await
            .ok()
            .and_then(|report| report.entered)?;
    assert_eq!(given.deferred, vec!["answering".to_owned()]);
    assert!(given.starts.is_empty() && given.proved.is_empty());
    machine.ctx.seams.engine = runs;
    let start = Action::Start(vec!["answering".to_owned()]);
    let report = crate::app::engine::lifecycle(&machine.ctx, &[], &start).await;
    assert!(report.is_ok(), "{report:?}");
    let first = report.ok()?.first;
    let proved = first.proved.into_iter();
    Some((
        proved.map(|one| (one.proof, one.came_to)).collect(),
        first.stopped,
    ))
}

#[tokio::test]
async fn the_next_start_of_a_service_never_asked_its_owed_proof_starts_it_and_asks_it() {
    let mut machine = owing("later", 200);
    assert_eq!(
        started_later(&mut machine).await,
        Some((
            vec![("answers".to_owned(), Some(Verdict::Passed))],
            Vec::new()
        ))
    );
    assert!(owed(&machine).is_empty());
    assert!(!machine.runner.ran("stop"));
}

#[tokio::test]
async fn a_proof_the_next_start_asks_that_does_not_hold_stops_the_service_and_holds_it_back() {
    let mut machine = owing("later-refused", 503);
    let (proved, stopped) = started_later(&mut machine).await.unwrap_or_default();
    assert!(
        matches!(proved.as_slice(), [(proof, Some(Verdict::Failed { .. }))] if proof == "answers"),
        "{proved:?}"
    );
    assert_eq!(stopped, vec!["answering".to_owned()]);
    let start = Action::Start(vec!["answering".to_owned()]);
    let again = crate::app::engine::lifecycle(&machine.ctx, &[], &start).await;
    assert_eq!(
        again.err().map(|problem| problem.code),
        Some(crate::error::codes::stack::SERVICE_OWED)
    );
}

/// A held-back service declaring egress, once the act giving it its key starts it, is
/// started with the egress written beside it.
#[tokio::test]
async fn the_act_that_starts_a_held_back_service_declaring_egress_starts_its_egress_too() {
    let egressed = PLUGIN.replace(
        "[[secret]]",
        "[service.egress]\nhosts = [{ host = \"api.themoviedb.org\", read_from = [\"server/index.ts:186\"] }]\n\n[[secret]]",
    );
    let mut machine = holding("owing-egressed", running(&["answering"]), &egressed);
    machine.ctx = machine
        .ctx
        .clone()
        .with_http(Fake::always(Answer::reply(200, "{}")));
    let directory = crate::app::project::directory(&machine.ctx).unwrap_or_default();
    assert!(std::fs::write(directory.join(crate::fence::HELD), "192.168.1.20\n").is_ok());

    assert!(entered(&machine).await.is_some());

    let started = machine.runner.seen().into_iter().any(|argv| {
        ["up", "answering", "answering-egress"]
            .iter()
            .all(|word| argv.iter().any(|said| said == word))
    });
    assert!(started, "{:?}", machine.runner.seen());
}

#[tokio::test]
async fn owed_proofs_that_held_where_the_record_cannot_be_kept_are_said_unsettled_with_why() {
    let machine = owing("unkept", 200);
    let record = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let mut staging = record.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    assert!(std::fs::create_dir_all(record.with_file_name(staging).join("held")).is_ok());

    let unasked =
        super::super::entering::entered(&machine.ctx, SECRET, &Entered::new("a-key".to_owned()))
            .await
            .ok()
            .and_then(|report| report.entered)
            .and_then(|one| one.unasked);

    assert!(
        unasked.as_deref().is_some_and(|why| why.starts_with(
            "the proofs held, and the record of what is installed could not be written: "
        )),
        "{unasked:?}"
    );
    assert_eq!(owed(&machine), vec!["answers".to_owned()]);
}

#[tokio::test]
async fn an_owed_proof_that_does_not_hold_stops_the_service_again_and_stays_owed() {
    let machine = owing("refused", 503);
    let (proved, stopped) = entered(&machine).await.unwrap_or_default();
    assert!(
        matches!(proved.as_slice(), [(proof, Some(Verdict::Failed { .. }))] if proof == "answers"),
        "{proved:?}"
    );
    assert_eq!(stopped, vec!["answering".to_owned()]);
    assert_eq!(owed(&machine), vec!["answers".to_owned()]);
    assert!(machine.runner.ran("stop"));
    assert!(crate::settings::Stores::of(&machine.ctx)
        .secrets
        .value(SECRET)
        .is_some());
    assert_eq!(profile(&machine).as_deref(), Some(crate::project::WAITING));
}

#[tokio::test]
async fn a_service_whose_owed_proof_did_not_hold_is_started_by_no_up_start_or_restart() {
    let machine = owing("kept-held", 503);
    assert!(entered(&machine).await.is_some());

    let up = crate::app::engine::invocation(&machine.ctx, &[], &Action::Up).await;
    assert!(up.as_ref().is_ok_and(|up| !up
        .command
        .iter()
        .any(|word| word == crate::project::WAITING)));
    assert_eq!(profile(&machine).as_deref(), Some(crate::project::WAITING));
    for action in [
        Action::Start(vec!["answering".to_owned()]),
        Action::Restart(vec!["answering".to_owned()]),
    ] {
        let refused = crate::app::engine::lifecycle(&machine.ctx, &[], &action).await;
        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(crate::error::codes::stack::SERVICE_OWED),
            "{action:?}"
        );
    }
}

#[tokio::test]
async fn changing_what_a_service_owed_a_proof_reads_starts_it_and_asks_that_proof_again() {
    let mut machine = owing("asked-again", 503);
    assert!(entered(&machine).await.is_some());
    machine.ctx = machine
        .ctx
        .clone()
        .with_http(Fake::always(Answer::reply(200, "{}")));

    let given = [("answering:region", Some("eu"))];
    let offer = change(asking(&machine.ctx, &given, None).await)
        .map(|one| one.agreement)
        .unwrap_or_default();
    let made = change(asking(&machine.ctx, &given, Some(&offer)).await);

    assert_eq!(
        made.as_ref().map(|one| one.starts.clone()),
        Some(vec!["answering".to_owned()])
    );
    assert_eq!(
        made.map(|one| one
            .proved
            .into_iter()
            .map(|proof| (proof.proof, proof.came_to))
            .collect::<Vec<_>>()),
        Some(vec![("answers".to_owned(), Some(Verdict::Passed))])
    );
    assert!(owed(&machine).is_empty());
    assert_ne!(profile(&machine).as_deref(), Some(crate::project::WAITING));
}

/// [`owing`], over a runner whose stop answers `stop` and every other call succeeds.
pub(super) fn unstoppable(name: &str, stop: Result<Output, Failure>) -> (Machine, Arc<Keyed>) {
    let mut machine = owing(name, 503);
    let runner = Keyed::answering(
        vec![("stop", stop)],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    );
    machine.ctx.seams.runner = runner.clone();
    (machine, runner)
}

/// What entering the key on `machine` reported it could not stop, and why.
async fn unstopped(machine: &Machine) -> Option<(Vec<String>, Vec<Unstopped>)> {
    super::super::entering::entered(&machine.ctx, SECRET, &Entered::new("a-key".to_owned()))
        .await
        .ok()
        .and_then(|report| report.entered)
        .map(|one| (one.stopped, one.unstopped))
}

#[tokio::test]
async fn a_service_the_engine_cannot_be_asked_to_stop_is_said_still_running_with_why() {
    let (machine, runner) = unstoppable(
        "unrun",
        Err(Failure::NotFound {
            program: "docker".to_owned(),
        }),
    );
    assert_eq!(
        unstopped(&machine).await,
        Some((
            Vec::new(),
            vec![Unstopped {
                service: "answering".to_owned(),
                because: "docker was not found".to_owned(),
            }]
        ))
    );
    assert!(runner.ran("stop"));
    assert_eq!(owed(&machine), vec!["answers".to_owned()]);
}

#[tokio::test]
async fn a_service_the_engine_refuses_to_stop_is_said_still_running_with_its_words() {
    let (machine, _) = unstoppable(
        "refused-stop",
        Ok(Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "no such service\n".to_owned(),
        }),
    );
    assert_eq!(
        unstopped(&machine).await,
        Some((
            Vec::new(),
            vec![Unstopped {
                service: "answering".to_owned(),
                because: "the container engine would not stop it: no such service".to_owned(),
            }]
        ))
    );
    assert_eq!(owed(&machine), vec!["answers".to_owned()]);
}

#[tokio::test]
async fn a_start_or_a_restart_naming_a_service_waiting_for_its_key_is_refused_naming_the_key() {
    let machine = holding("owing-unkeyed", running(&["answering"]), PLUGIN);
    assert_eq!(profile(&machine).as_deref(), Some(crate::project::WAITING));

    for action in [
        Action::Start(vec!["answering".to_owned()]),
        Action::Restart(vec!["answering".to_owned()]),
    ] {
        let refused = crate::app::engine::lifecycle(&machine.ctx, &[], &action)
            .await
            .err();
        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(crate::error::codes::stack::SERVICE_WAITING),
            "{action:?}"
        );
        let detail = refused
            .and_then(|problem| problem.detail)
            .unwrap_or_default();
        assert!(detail.contains(SECRET), "{action:?}: {detail}");
    }
}

#[tokio::test]
async fn every_path_to_the_engine_refuses_a_start_naming_a_service_waiting_for_its_key() {
    let machine = holding("owing-unkeyed-paths", running(&["answering"]), PLUGIN);
    let answering = vec!["answering".to_owned()];
    let waiting = Some(crate::error::codes::stack::SERVICE_WAITING);

    let alone = crate::app::engine::started_alone(&machine.ctx, &answering).await;
    assert_eq!(
        alone.err().map(|problem| problem.code),
        waiting,
        "started alone"
    );
    for action in [
        Action::Start(answering.clone()),
        Action::Restart(answering.clone()),
    ] {
        let invoked = crate::app::engine::invocation(&machine.ctx, &[], &action).await;
        assert_eq!(
            invoked.err().map(|problem| problem.code),
            waiting,
            "{action:?}"
        );
    }
    let booted = crate::app::engine::booted(&machine.ctx, &[], &Action::Start(answering)).await;
    assert_eq!(booted.err().map(|problem| problem.code), waiting, "booted");
}
