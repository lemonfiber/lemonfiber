//! A part whose adapter still owes the proof that it speaks what it says: claimed first,
//! before that proof is asked, and stopped again and refused where the claim fails.

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{
    answering, asked_at, claimed, claiming, entered, Machine, ADAPTER, CLAIM, OWNER, READY,
};
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::seed::State;
use crate::stack::compose::Action;

/// Where the adapter answers what it speaks.
const ABOUT: &str = "/lemonfiber/adapter/v1/about";

/// `machine`'s record of what is installed, rewritten with the adapter owing the proof
/// that it speaks what it says.
fn owing_its_speaking_proof(machine: &Machine) {
    let at = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let mut register = std::fs::read_to_string(&at)
        .ok()
        .and_then(|text| crate::plugin::Register::parse(&text).ok())
        .unwrap_or_else(crate::plugin::Register::empty);
    register.changing("answering", |one| {
        one.owed = vec![crate::plugin::speaking(ADAPTER).proof];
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
async fn a_restart_a_seed_names_of_a_service_owed_a_proof_is_refused_and_one_a_proof_asks_is_not() {
    let mut machine = claiming("owed-named", answering(&["ours"], &["ours"]));
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    assert!(entered(&machine).await.is_ok());
    owing_its_speaking_proof(&machine);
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
        (OWNER, vec![Answer::reply(200, "\"ours\"")]),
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
