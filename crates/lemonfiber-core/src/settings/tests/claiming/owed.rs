//! A part whose adapter still owes the proof that it speaks what it says: claimed first,
//! before that proof is asked, and stopped again and refused where the claim fails.

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Keyed;

use super::{
    answering, asked_at, claimed, claiming, entered, stopped_the_part, Machine, ADAPTER, CLAIM,
    OWNER, READY,
};
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::ports::process::Output;
use crate::seed::State;
use crate::stack::compose::Action;

/// Where the adapter answers what it speaks.
const ABOUT: &str = "/lemonfiber/adapter/v1/about";

/// The digest the plugin pins the part by.
const PINNED: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// `machine`'s record of what is installed, rewritten with the adapter owing the proof
/// that it speaks what it says.
fn owing_its_speaking_proof(machine: &Machine) {
    owing(machine, false);
}

/// As [`owing_its_speaking_proof`], that proof asked and not held where `asked`.
fn owing(machine: &Machine, asked: bool) {
    let at = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let mut register = std::fs::read_to_string(&at)
        .ok()
        .and_then(|text| crate::plugin::Register::parse(&text).ok())
        .unwrap_or_else(crate::plugin::Register::empty);
    register.changing("answering", |one| {
        one.owed = vec![crate::plugin::speaking(ADAPTER).proof];
        one.marked
            .extend(asked.then(|| crate::test_support::a_mark(ADAPTER)));
    });
    assert_eq!(
        register
            .holds("answering")
            .map(crate::plugin::Installed::owing),
        Some(vec![ADAPTER.to_owned()])
    );
    assert!(std::fs::write(&at, register.to_json().unwrap_or_default()).is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_owes_its_speaking_proof_is_claimed_first_and_refused_open() {
    let http = answering(&["open"], &["open"]);
    let mut machine = claiming("owed-speaking", http.clone());
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    owing_its_speaking_proof(&machine);

    let refused = entered(&machine).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert!(asked_at(&http, CLAIM) >= 1);
    let stops: Vec<Vec<String>> = machine
        .runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "stop"))
        .collect();
    assert!(
        stops
            .iter()
            .any(|argv| argv.iter().any(|word| word == "answering")),
        "{stops:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_restart_a_seed_names_after_a_proof_failed_is_refused_and_one_that_asks_it_is_not() {
    let mut machine = claiming("owed-named", answering(&["ours"], &["ours"]));
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    assert!(entered(&machine).await.is_ok());
    owing(&machine, true);
    let restart = Action::Restart(vec![ADAPTER.to_owned()]);
    let admitted = |chooser| crate::app::engine::admitted(&machine.ctx, &restart, None, chooser);

    let named = admitted(crate::app::engine::Chooser::Naming);
    let proving = admitted(crate::app::engine::Chooser::Proving);

    assert!(
        named.is_err(),
        "a restart a seed names passed a hold for a proof owed"
    );
    assert!(proving.is_ok(), "{proving:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_owes_its_speaking_proof_is_claimed_once_its_adapter_says_it_answers()
{
    let about =
        serde_json::json!({ "speaks": ["owner.claim@1"], "upstream": "answering", "releases": [] })
            .to_string();
    let http = Fake::by_path_in_turn(vec![
        (
            READY,
            vec![
                Answer::reply(200, "false"),
                Answer::reply(200, "false"),
                Answer::reply(200, "true"),
            ],
        ),
        (CLAIM, vec![Answer::reply(200, "\"ours\"")]),
        (
            OWNER,
            vec![
                Answer::reply(200, "\"open\""),
                Answer::reply(200, "\"ours\""),
            ],
        ),
        (ABOUT, vec![Answer::reply(200, about)]),
    ]);
    let mut machine = claiming("owed-claimed", http.clone());
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    owing_its_speaking_proof(&machine);

    let states = claimed(&machine).await;

    assert_eq!(states, Some(vec![State::Wired]));
    assert_eq!(asked_at(&http, CLAIM), 1);
    let order: Vec<String> = http
        .requests()
        .iter()
        .map(|one| one.url.clone())
        .filter(|url| url.ends_with(READY) || url.ends_with(CLAIM))
        .collect();
    assert_eq!(
        order.iter().position(|url| url.ends_with(CLAIM)),
        Some(3),
        "{order:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_its_stop_left_running_is_asked_none_of_the_proofs_owed_in_front_of_it() {
    let http = answering(&["open"], &["open"]);
    let mut machine = claiming("owed-unstopped", http.clone());
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    owing_its_speaking_proof(&machine);
    let runner = Keyed::answering(
        vec![(
            "stop",
            Ok(Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "it would not stop".to_owned(),
            }),
        )],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    );
    machine.ctx.seams.runner = runner.clone();

    let refused = entered(&machine).await.err();

    let detail = refused.as_ref().and_then(|problem| problem.detail.clone());
    assert!(
        detail
            .as_deref()
            .is_some_and(|said| said.contains("answering is still running")),
        "{refused:?}"
    );
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
    assert!(asked_at(&http, CLAIM) >= 1);
    assert_eq!(asked_at(&http, ABOUT), 0);
}

#[tokio::test(start_paused = true)]
async fn a_part_declared_unmanaged_is_started_and_proved_and_claimed_by_nobody() {
    let about = serde_json::json!({
        "speaks": ["owner.claim@1"],
        "upstream": "answering",
        "releases": [{ "version": "1.0.0", "digest": PINNED }],
    })
    .to_string();
    let http = Fake::by_path(vec![
        (READY, Answer::reply(200, "true")),
        (CLAIM, Answer::reply(200, "\"ours\"")),
        (OWNER, Answer::reply(401, "")),
        (ABOUT, Answer::reply(200, about)),
    ]);
    let mut machine = claiming("owed-unmanaged", http.clone());
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    machine.ctx.settings.unmanaged = vec![("answering".to_owned(), "mine to run".to_owned())];
    owing_its_speaking_proof(&machine);

    let states = claimed(&machine).await;

    assert_eq!(states, Some(Vec::new()));
    assert!(asked_at(&http, ABOUT) >= 1);
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!machine.runner.ran("stop"), "{:?}", machine.runner.seen());
}
