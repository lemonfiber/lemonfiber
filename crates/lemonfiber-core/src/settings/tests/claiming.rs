//! The first start of a service held back for its key, by the act that enters the key:
//! the part in front of it claimed as soon as it answers, stopped again and the act refused
//! where it cannot be, and claimed again by the next start of a form holding it.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{Keyed, Question};
use lemonfiber_ports::process::Output;

use super::changing::{holding, Machine};
use super::owing::SECRET;
use crate::app::Entered;
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::error::Problem;
use crate::model::SettingsReport;
use crate::seed::State;
use crate::stack::compose::Action;

mod alone;
mod chained;
mod drifted;
mod fronting;
mod owed;
mod ready;
mod recorded;
mod resetting;
mod restarted;
mod seeding;
mod switching;
mod unchecked;
mod unheld;
#[cfg(unix)]
mod unreadable;
mod unrelated;
mod waiting;

/// The adapter in front of the held-back service, declared `with` it.
const ADAPTER: &str = "answering-adapter";

/// Where the adapter answers `claim`.
const CLAIM: &str = "/lemonfiber/owner.claim/v1/claim";

/// Who chose the starts and restarts lemonfiber builds for an install, a claim or a proof.
const PROVING: crate::app::engine::Chooser = crate::app::engine::Chooser::Proving;

/// Where the adapter answers `owner`.
const OWNER: &str = "/lemonfiber/owner.claim/v1/owner";

/// Where the adapter answers whether its upstream answers.
const READY: &str = "/lemonfiber/adapter/v1/ready";

/// The value lemonfiber minted for the account the adapter claims the part with.
fn minted() -> String {
    ["minted", "for", "the", "claim"].join("-")
}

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

[[service]]
id          = "answering-adapter"
name        = "Answering adapter"
image       = "example.invalid/answering-adapter"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "optional"
listens     = 8080
speaks      = ["owner.claim@1"]
fronts      = "answering"
with        = "answering"
upstream    = { password = { secret = "admin-password" } }

[[secret]]
id            = "private-key"
of            = "answering"
why           = "Opens what it answers"
recorded_with = "minted"

[[secret]]
id     = "admin-password"
of     = "answering"
minted = "password"
why    = "The password of the account the adapter claims it for"
"#;

/// A machine with the answering plugin installed, its service held back for its key, the
/// adapter in front of it reachable with its key and answering over `http`, and the
/// password it claims with minted.
fn claiming(name: &str, http: Arc<Fake>) -> Machine {
    claiming_from(name, http, PLUGIN)
}

/// As [`claiming`], with the plugin `plugin` describes.
fn claiming_from(name: &str, http: Arc<Fake>, plugin: &str) -> Machine {
    let engine = crate::test_support::contracted_engine(&["answering", ADAPTER]);
    claiming_over(name, http, plugin, engine)
}

/// As [`claiming_from`], over `engine`.
fn claiming_over(
    name: &str,
    http: Arc<Fake>,
    plugin: &str,
    engine: lemonfiber_fixtures::support::Reporting,
) -> Machine {
    let mut machine = holding(&format!("claiming-{name}"), engine, plugin);
    let project = machine
        .document
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let key = crate::plugin::key_file(&project, ADAPTER);
    assert!(std::fs::create_dir_all(key.parent().unwrap_or(&key)).is_ok());
    assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
    let value = minted();
    let name = crate::settings::named("answering", "admin-password");
    let at = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    assert!(crate::settings::kept(
        &at,
        &[crate::settings::Keeping {
            name: &name,
            value: &value,
            from: crate::settings::Source::Minted,
            at: 1,
        }],
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(()),
    )
    .is_ok());
    machine.ctx = machine.ctx.clone().with_http(http);
    machine
}

/// The adapter saying its upstream answers, and answering `claim`, and then `owner`, with
/// who holds the part, each in turn.
fn answering(claimed: &[&str], owner: &[&str]) -> Arc<Fake> {
    let said = |owners: &[&str]| -> Vec<Answer> {
        owners
            .iter()
            .map(|one| Answer::reply(200, format!("\"{one}\"")))
            .collect()
    };
    Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, said(claimed)),
        (OWNER, said(owner)),
    ])
}

/// What entering the key on `machine` answers.
async fn entered(machine: &Machine) -> Result<SettingsReport, Box<Problem>> {
    super::super::entering::entered(&machine.ctx, SECRET, &Entered::new("a-key".to_owned())).await
}

/// Each claim entering the key on `machine` reported, as its state.
async fn claimed(machine: &Machine) -> Option<Vec<State>> {
    entered(machine)
        .await
        .ok()
        .and_then(|report| report.entered)
        .map(|one| one.claimed.into_iter().map(|wiring| wiring.state).collect())
}

/// Whether any of `seen` is a stop naming the part, by its service or by its container.
fn stopped_the_part(seen: &[Vec<String>]) -> bool {
    seen.iter().any(|argv| {
        argv.iter().any(|word| word == "stop")
            && argv
                .iter()
                .any(|word| word == "answering" || word == "id-answering")
    })
}

/// Whether a start of a form came to the part left unclaimed: named so in its report, or
/// refused as that, where the start then ended before it settled.
fn left_the_part_unclaimed(started: &Result<crate::model::LifecycleReport, Box<Problem>>) -> bool {
    match started {
        Ok(report) => report
            .first
            .unclaimed
            .iter()
            .map(|one| one.service.as_str())
            .eq(["answering"]),
        Err(refused) => {
            refused.code == UNCLAIMED_STOPPED
                && refused
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.starts_with("answering"))
        }
    }
}

/// `first` but for the part standing open without its port, which the engine of these tests
/// publishes nowhere.
fn but_unpublished(mut first: crate::model::FirstStart) -> crate::model::FirstStart {
    first
        .opened
        .retain(|one| one.connection != "Answering open to the household");
    first
}

/// Every request the adapter was asked at `path`.
fn asked_at(http: &Fake, path: &str) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(path))
        .count()
}

#[tokio::test(start_paused = true)]
async fn the_act_that_first_starts_a_held_back_part_claims_it_as_soon_as_it_answers() {
    let http = answering(&["ours"], &["open", "ours"]);
    let machine = claiming("claimed", http.clone());

    let said = entered(&machine).await.ok().and_then(|one| one.entered);

    let (made, opened) = said
        .map(|one| (one.claimed, one.opened))
        .unwrap_or_default();
    assert_eq!(
        made.iter().map(|one| &one.state).collect::<Vec<_>>(),
        [&State::Wired]
    );
    assert_eq!(
        opened
            .iter()
            .map(|one| one.connection.as_str())
            .collect::<Vec<_>>(),
        ["Answering open to the household"]
    );
    assert_eq!(asked_at(&http, CLAIM), 1);
    assert!(!machine.runner.ran("stop"));
}

#[tokio::test(start_paused = true)]
async fn a_part_somebody_else_holds_is_reported_refused_and_left_running() {
    let http = answering(&["theirs"], &["theirs"]);
    let machine = claiming("theirs", http);

    let states = claimed(&machine).await.unwrap_or_default();
    assert_eq!(states.len(), 1, "{states:?}");
    assert!(
        matches!(states.first(), Some(State::Refused { .. })),
        "{states:?}"
    );
    assert!(!machine.runner.ran("stop"));
}

/// The adapter saying its upstream answers and that nobody holds the part, refusing the
/// claim, and then answering `owner` with who holds the part.
fn refusing_then(owner: &str) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, vec![Answer::reply(403, "no")]),
        (
            OWNER,
            vec![
                Answer::reply(200, "\"open\""),
                Answer::reply(200, format!("\"{owner}\"")),
            ],
        ),
    ])
}

#[tokio::test(start_paused = true)]
async fn a_refused_claim_of_a_part_somebody_else_holds_is_said_refused_and_left_running() {
    let machine = claiming("refused-theirs", refusing_then("theirs"));

    let states = claimed(&machine).await;

    assert!(
        matches!(states.as_deref(), Some([State::Refused { .. }])),
        "{states:?}"
    );
    assert!(!machine.runner.ran("stop"), "{:?}", machine.runner.seen());
}

#[tokio::test(start_paused = true)]
async fn a_refused_claim_of_a_part_lemonfiber_holds_is_said_claimed_and_left_running() {
    let machine = claiming("refused-ours", refusing_then("ours"));

    let states = claimed(&machine).await;

    assert_eq!(states, Some(vec![State::Wired]));
    assert!(!machine.runner.ran("stop"), "{:?}", machine.runner.seen());
}

#[tokio::test(start_paused = true)]
async fn a_refused_claim_of_a_part_nobody_holds_stops_it_again() {
    let machine = claiming("refused-open", refusing_then("open"));

    let refused = entered(&machine).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_still_open_after_its_claim_is_stopped_again_and_the_act_refused_keeping_the_key() {
    let http = answering(&["open"], &["open"]);
    let machine = claiming("open", http);

    let refused = entered(&machine).await.err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    let detail = refused
        .as_ref()
        .and_then(|problem| problem.detail.clone())
        .unwrap_or_default();
    assert!(
        detail.contains("answering, claimed through answering-adapter"),
        "{detail}"
    );
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
    assert!(crate::settings::Stores::of(&machine.ctx)
        .secrets
        .value(SECRET)
        .is_some());
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_does_not_answer_is_stopped_again_and_the_act_refused() {
    let machine = claiming("silent", Fake::by_path(Vec::new()));

    let refused = entered(&machine).await.err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_stopped_unclaimed_is_claimed_again_by_the_next_start_of_its_form() {
    let http = answering(&["open", "ours"], &["open"]);
    let machine = claiming("again", http.clone());
    assert!(entered(&machine).await.is_err());

    let up = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    let first = up.map(|report| report.first).unwrap_or_default();
    assert!(first.unclaimed.is_empty(), "{first:?}");
    assert_eq!(
        first
            .claimed
            .iter()
            .map(|wiring| &wiring.state)
            .collect::<Vec<_>>(),
        vec![&State::Wired]
    );
    assert_eq!(asked_at(&http, CLAIM), 2);
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_names_the_claim_it_would_ask_and_asks_none() {
    let http = answering(&["ours"], &["ours"]);
    let mut machine = claiming("rehearsed", http.clone());
    machine.ctx = machine.ctx.clone().rehearsing();

    let states = claimed(&machine).await.unwrap_or_default();
    assert!(
        matches!(states.as_slice(), [State::WouldWire { .. }]),
        "{states:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!machine.runner.ran("stop"));
}

#[tokio::test(start_paused = true)]
async fn nothing_of_the_minted_password_reaches_the_report_or_the_journal() {
    for (name, claimed) in [("kept-ours", "ours"), ("kept-open", "open")] {
        let machine = claiming(name, answering(&[claimed], &["open", claimed]));

        let said = match entered(&machine).await {
            Ok(report) => serde_json::to_string(&report).unwrap_or_default(),
            Err(problem) => serde_json::to_string(&problem).unwrap_or_default(),
        };
        let journal = crate::app::targets::layout(&machine.ctx)
            .map(|paths| std::fs::read_to_string(paths.journal()).unwrap_or_default())
            .unwrap_or_default();

        assert!(!said.is_empty(), "{name}");
        assert!(!journal.is_empty(), "{name}");
        assert!(!said.contains(&minted()), "{name}");
        assert!(!journal.contains(&minted()), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_adapter_that_echoes_the_minted_password_in_its_refusal_has_it_withheld() {
    let echoed = format!(
        r#"{{"type":"refused","detail":"could not sign in as {}"}}"#,
        minted()
    );
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (
            CLAIM,
            vec![Answer::served(500, "application/problem+json", echoed)],
        ),
        (OWNER, vec![Answer::reply(200, "\"open\"")]),
    ]);
    let machine = claiming("echoing", http.clone());

    let refused = entered(&machine).await.err();

    assert_eq!(asked_at(&http, CLAIM), 1);
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    let said = serde_json::to_string(&refused).unwrap_or_default();
    assert!(
        !said.contains(&minted()),
        "the minted password reached the refusal"
    );
    assert!(said.contains("could not sign in as <withheld>"), "{said}");
}

/// The answering plugin, its service held back for a region only the operator gives
/// rather than for its key.
fn waiting_for_a_region() -> String {
    PLUGIN
        .replace(
            r#"PRIVATE_KEY = { secret = "private-key" }"#,
            r#"REGION      = { setting = "answering:region", default = "nowhere", recorded_with = "eu" }"#,
        )
        .replace(
            "[[secret]]\nid            = \"private-key\"\nof            = \"answering\"\nwhy           = \"Opens what it answers\"\nrecorded_with = \"minted\"\n\n",
            "",
        )
}

#[tokio::test(start_paused = true)]
async fn a_change_read_without_its_agreement_claims_stops_and_records_nothing() {
    let http = answering(&["open"], &["open"]);
    let machine = claiming_from("unagreed", http.clone(), &waiting_for_a_region());
    let register = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let baseline = machine.env.with_file_name(crate::config::paths::BASELINE);
    let recorded = std::fs::read(&register).unwrap_or_default();
    let baselined = std::fs::read(&baseline).ok();

    let offered = super::changing::asked(&machine.ctx, "answering:region", Some("eu"), None).await;

    let change = offered.ok().and_then(|report| report.change);
    assert!(
        change
            .as_ref()
            .is_some_and(|one| one.starts.contains(&"answering".to_owned())),
        "{change:?}"
    );
    assert_eq!(
        change.as_ref().map(|one| one.claimed.len()),
        Some(1),
        "{change:?}"
    );
    assert!(
        change.as_ref().is_some_and(|one| one
            .claimed
            .iter()
            .all(|wiring| matches!(wiring.state, State::WouldWire { .. }))),
        "{change:?}"
    );
    assert!(http.requests().is_empty());
    assert!(!machine.runner.ran("stop"));
    assert_eq!(std::fs::read(&register).unwrap_or_default(), recorded);
    assert_eq!(std::fs::read(&baseline).ok(), baselined);
}

#[tokio::test(start_paused = true)]
async fn a_start_that_fails_still_stops_again_each_part_it_could_not_claim() {
    let http = answering(&["open"], &["open"]);
    let mut machine = claiming("failing", http.clone());
    assert!(entered(&machine).await.is_err());
    let runner = Keyed::answering(
        vec![(
            "up",
            Ok(Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "it fell over".to_owned(),
            }),
        )],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    );
    machine.ctx.seams.runner = runner.clone();

    let up = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    let first = up.map(|report| report.first).unwrap_or_default();
    assert_eq!(
        first
            .unclaimed
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        vec!["answering"]
    );
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_start_a_registry_keeps_refusing_still_stops_again_each_part_it_could_not_claim() {
    let http = answering(&["open"], &["open"]);
    let mut machine = claiming("throttled", http.clone());
    assert!(entered(&machine).await.is_err());
    let limited = "error from registry: retry-after: 29.087µs, allowed: 44000/minute";
    let runner = Keyed::answering(
        vec![("up", Ok(lemonfiber_fixtures::support::refused(limited)))],
        Ok(lemonfiber_fixtures::support::spoke("")),
    );
    machine.ctx.seams.runner = runner.clone();

    let up = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    assert!(left_the_part_unclaimed(&up), "{up:?}");
    let detail = up
        .err()
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert!(
        detail.contains("the start then ended before it settled"),
        "{detail}"
    );
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_first_start_on_an_engine_that_cannot_say_what_runs_claims_what_it_started() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let mut machine = claiming("unlisted", http);
    assert!(entered(&machine).await.is_err());
    machine.ctx.seams.engine = Arc::new(
        crate::test_support::contracted_engine(&["answering", ADAPTER]).refusing(&[Question::List]),
    );

    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    assert!(left_the_part_unclaimed(&started), "{started:?}");
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_first_started_part_left_restarting_is_stopped_again_and_named_unclaimed() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let mut machine = claiming("restarting", http);
    assert!(entered(&machine).await.is_err());
    let published: Vec<(&str, &str, u16)> = ["answering", ADAPTER]
        .iter()
        .map(|service| (*service, "127.0.0.1", crate::test_support::CONTRACTED_PORT))
        .collect();
    machine.ctx.seams.engine = Arc::new(
        lemonfiber_fixtures::support::Reporting::holding(
            &["answering", ADAPTER],
            crate::ports::docker::Lifecycle::Restarting,
            crate::ports::docker::Health::None,
        )
        .publishing(&published),
    );

    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    assert!(left_the_part_unclaimed(&started), "{started:?}");
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_restart_of_a_part_stopped_unclaimed_claims_it_or_stops_it_again() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let machine = claiming("restarted", http.clone());
    assert!(entered(&machine).await.is_err());
    let stops = machine
        .runner
        .seen()
        .iter()
        .filter(|argv| argv.contains(&"stop".to_owned()))
        .count();

    let restarted = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Restart(vec!["answering".to_owned()]),
    )
    .await;

    let first = restarted.map(|report| report.first).unwrap_or_default();
    assert_eq!(
        first
            .unclaimed
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        vec!["answering"],
        "{first:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 2);
    let seen = machine.runner.seen();
    let restart = seen
        .iter()
        .rposition(|argv| argv.contains(&"restart".to_owned()));
    let stop = seen
        .iter()
        .rposition(|argv| argv.contains(&"stop".to_owned()));
    assert!(restart.is_some() && stop > restart, "{seen:?}");
    assert_eq!(
        seen.iter()
            .filter(|argv| argv.contains(&"stop".to_owned()))
            .count(),
        stops + 1
    );
}

#[tokio::test(start_paused = true)]
async fn a_start_or_restart_lemonfiber_builds_itself_passes_the_one_gate() {
    let machine = claiming("gated-door", answering(&["ours"], &["ours"]));
    let named = vec!["answering".to_owned()];

    for action in [Action::Restart(named.clone()), Action::Start(named.clone())] {
        let refused = crate::app::engine::admitted(&machine.ctx, &action, None, PROVING).err();
        assert_eq!(
            refused.map(|problem| problem.code),
            Some(crate::error::codes::stack::SERVICE_WAITING),
            "{action:?}"
        );
    }
    assert!(entered(&machine).await.is_ok());
    assert!(
        crate::app::engine::admitted(&machine.ctx, &Action::Restart(named), None, PROVING).is_ok()
    );
}

#[tokio::test(start_paused = true)]
async fn a_start_or_restart_lemonfiber_builds_is_refused_where_what_is_installed_cannot_be_read() {
    let machine = claiming("gated-unread", answering(&["ours"], &["ours"]));
    let register = machine.env.with_file_name(crate::config::paths::PLUGINS);
    assert!(std::fs::remove_file(&register).is_ok());
    assert!(std::fs::create_dir_all(&register).is_ok());

    let refused = crate::app::engine::admitted(
        &machine.ctx,
        &Action::Restart(vec!["answering".to_owned()]),
        None,
        PROVING,
    );

    assert!(refused.is_err());
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_restart_of_a_part_already_claimed_names_no_claim_and_asks_none() {
    let http = answering(&["ours"], &["ours"]);
    let machine = claiming("rehearsed-restart", http.clone());
    assert!(entered(&machine).await.is_ok());
    let asked = asked_at(&http, CLAIM);
    let ctx = machine.ctx.clone().rehearsing();

    let restarted =
        crate::app::engine::lifecycle(&ctx, &[], &Action::Restart(vec!["answering".to_owned()]))
            .await;

    let first = restarted.map(|report| report.first);
    assert!(
        first
            .as_ref()
            .is_ok_and(|first| first.claimed.is_empty() && first.unclaimed.is_empty()),
        "{first:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), asked);
}

#[tokio::test(start_paused = true)]
async fn a_first_start_over_a_lost_baseline_claims_the_part_and_leaves_the_record_as_it_was() {
    let http = answering(&["ours"], &["open", "ours"]);
    let machine = claiming("lost-baseline", http.clone());
    let baseline = machine.env.with_file_name(crate::config::paths::BASELINE);
    assert!(std::fs::write(&baseline, "not a baseline").is_ok());

    let states = claimed(&machine).await;

    assert_eq!(states, Some(vec![State::Wired]));
    assert_eq!(
        std::fs::read_to_string(&baseline).ok().as_deref(),
        Some("not a baseline")
    );
}
