//! A part that takes its claim only once its upstream starts again, while that upstream
//! and its adapter still owe their proofs: started again as the claim's restart, before
//! any proof is asked, and stopped again by the first start where it is still open once
//! it has.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{asked_at, claimed, claiming, entered, Machine, ADAPTER, CLAIM, OWNER, READY};
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::seed::State;

/// The adapter saying the part is open, answering its claim only on a restart, then `owner`
/// for who holds the part, and what it speaks.
fn restarting_then(owner: &str) -> Arc<Fake> {
    let about =
        serde_json::json!({ "speaks": ["owner.claim@1"], "upstream": "answering", "releases": [] })
            .to_string();
    Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, vec![Answer::reply(200, "\"on-restart\"")]),
        (
            OWNER,
            vec![
                Answer::reply(200, "\"open\""),
                Answer::reply(200, format!("\"{owner}\"")),
            ],
        ),
        (
            "/lemonfiber/adapter/v1/about",
            vec![Answer::reply(200, about)],
        ),
    ])
}

/// `machine`'s record of what is installed, rewritten with the part owing a proof that it
/// runs and its adapter the proof that it speaks what it says.
fn both_owing(machine: &mut Machine) {
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    let at = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let mut register = std::fs::read_to_string(&at)
        .ok()
        .and_then(|text| crate::plugin::Register::parse(&text).ok())
        .unwrap_or_else(crate::plugin::Register::empty);
    let run = serde_json::from_str(r#"{ "args": ["--version"] }"#).ok();
    register.changing("answering", |one| {
        one.run_proofs = run
            .into_iter()
            .map(|run| crate::plugin::RunProof {
                proof: "answering-runs".to_owned(),
                title: "it runs".to_owned(),
                why: "a part that does not run holds nothing".to_owned(),
                service: "answering".to_owned(),
                run,
                expect: lemonfiber_plugin::Expect::default(),
            })
            .collect();
        one.owed = vec![
            "answering-runs".to_owned(),
            crate::plugin::speaking(ADAPTER).proof,
        ];
    });
    assert_eq!(
        register
            .holds("answering")
            .map(crate::plugin::Installed::owing),
        Some(vec!["answering".to_owned(), ADAPTER.to_owned()])
    );
    assert!(std::fs::write(&at, register.to_json().unwrap_or_default()).is_ok());
}

/// Whether any of `seen` restarts the part.
fn restarted_the_part(seen: &[Vec<String>]) -> bool {
    seen.iter().any(|argv| {
        argv.iter().any(|word| word == "restart") && argv.iter().any(|word| word == "answering")
    })
}

#[tokio::test(start_paused = true)]
async fn a_claim_an_owed_part_takes_on_restart_starts_it_again_and_holds() {
    let http = restarting_then("ours");
    let mut machine = claiming("owed-restarted", http.clone());
    both_owing(&mut machine);

    let states = claimed(&machine).await;

    assert_eq!(states, Some(vec![State::Wired]));
    assert_eq!(asked_at(&http, CLAIM), 1);
    let seen = machine.runner.seen();
    assert!(restarted_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_still_open_once_its_claim_restarted_it_is_stopped_again_and_refused() {
    let http = restarting_then("open");
    let mut machine = claiming("owed-restarted-open", http.clone());
    both_owing(&mut machine);

    let refused = entered(&machine).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert!(
        refused
            .as_ref()
            .and_then(|problem| problem.detail.as_deref())
            .is_some_and(|detail| detail.contains("anybody may still take it")),
        "{refused:?}"
    );
    let seen = machine.runner.seen();
    let restart = seen.iter().position(|argv| {
        argv.iter().any(|word| word == "restart") && argv.iter().any(|word| word == "answering")
    });
    let stop = seen.iter().rposition(|argv| {
        argv.iter().any(|word| word == "stop") && argv.iter().any(|word| word == "answering")
    });
    assert!(restart.is_some() && stop > restart, "{seen:?}");
    let stops: Vec<&Vec<String>> = seen
        .iter()
        .filter(|argv| {
            argv.iter().any(|word| word == "stop") && argv.iter().any(|word| word == "answering")
        })
        .collect();
    assert_eq!(stops.len(), 1, "{seen:?}");
    assert!(
        stops
            .iter()
            .all(|argv| argv.iter().any(|word| word == ADAPTER)),
        "{seen:?}"
    );
}
