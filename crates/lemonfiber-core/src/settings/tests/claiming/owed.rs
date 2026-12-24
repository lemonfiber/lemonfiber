//! A part whose adapter still owes the proof that it speaks what it says: claimed first,
//! before that proof is asked, and stopped again and refused where the claim fails.

use super::{answering, asked_at, claiming, entered, ADAPTER, CLAIM};
use crate::error::codes::life::UNCLAIMED_STOPPED;

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_owes_its_speaking_proof_is_claimed_first_and_refused_open() {
    let http = answering(&["open"], &["open"]);
    let mut machine = claiming("owed-speaking", http.clone());
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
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
