//! A part started on its own, outside any form's start: first-started as every start's
//! is, claimed or stopped again.

use super::{answering, asked_at, claiming, entered, ADAPTER, CLAIM};
use crate::error::codes::life::UNCLAIMED_STOPPED;

/// Each argument vector the machine's runner was handed that stops something.
fn stops(machine: &super::Machine) -> Vec<Vec<String>> {
    machine
        .runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "stop"))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_part_started_alone_that_cannot_be_claimed_is_stopped_again_and_refused() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let machine = claiming("alone", http.clone());
    assert!(entered(&machine).await.is_err());
    let stopped_before = stops(&machine).len();

    let alone = crate::app::engine::started_alone(&machine.ctx, &["answering".to_owned()]).await;

    assert_eq!(
        alone.err().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert_eq!(asked_at(&http, CLAIM), 2);
    let after = stops(&machine);
    assert!(
        after
            .iter()
            .skip(stopped_before)
            .any(|argv| argv.iter().any(|word| word == "answering")),
        "{after:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_a_filler_brings_back_that_cannot_be_claimed_is_stopped_again_and_said() {
    let http = answering(&["open", "open"], &["open", "open"]);
    let machine = claiming("parted", http.clone());
    assert!(entered(&machine).await.is_err());
    let stopped_before = stops(&machine).len();
    let stack = machine
        .document
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();

    let brought = crate::app::engine::ran(&machine.ctx, &stack, "answering", true).await;

    assert!(
        brought
            .as_ref()
            .err()
            .is_some_and(|why| why.starts_with("answering")),
        "{brought:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 2);
    let seen = machine.runner.seen();
    assert!(
        seen.iter().any(|argv| {
            argv.iter().any(|word| word == "up")
                && argv.iter().any(|word| word == "answering")
                && argv.iter().any(|word| word == ADAPTER)
        }),
        "{seen:?}"
    );
    let after = stops(&machine);
    assert!(
        after
            .iter()
            .skip(stopped_before)
            .any(|argv| argv.iter().any(|word| word == "answering")),
        "{after:?}"
    );
}
