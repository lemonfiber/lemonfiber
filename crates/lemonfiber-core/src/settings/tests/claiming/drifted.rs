//! A part the baseline records as claimed that a first start finds open again: asked to
//! claim it again with the same password, and left running once it holds.

use super::{answering, asked_at, claiming, entered, CLAIM, OWNER};
use crate::seed::State;
use crate::stack::compose::Action;

#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_and_found_open_is_claimed_again_and_left_running() {
    let http = answering(&["ours", "ours"], &["open", "open", "open", "ours"]);
    let machine = claiming("drifted", http.clone());
    assert!(entered(&machine).await.is_ok());
    let stops = |seen: &[Vec<String>]| {
        seen.iter()
            .filter(|argv| argv.iter().any(|word| word == "stop"))
            .count()
    };
    let stopped_before = stops(&machine.runner.seen());

    let up = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    let first = up.map(|report| report.first);
    assert!(
        first.as_ref().is_ok_and(|first| first.unclaimed.is_empty()
            && first
                .claimed
                .iter()
                .map(|wiring| &wiring.state)
                .eq([&State::Wired])),
        "{first:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 2);
    assert!(asked_at(&http, OWNER) >= 1);
    assert_eq!(stops(&machine.runner.seen()), stopped_before);
}
