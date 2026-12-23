use std::sync::Arc;

use lemonfiber_fixtures::support::Recording;

use super::{fetched, held_apart};
use crate::migration::version::Jump;
use crate::ports::process::{Output, Runner};
use crate::test_support::a_context;
use crate::update::Change;

/// A change moving `service` a minor step.
fn change(service: &str) -> Change {
    Change {
        service: service.to_owned(),
        current: "1.0.0".to_owned(),
        target: "1.1.0".to_owned(),
        jump: Jump::Minor,
        irreversible: false,
        refused: false,
        because: String::new(),
    }
}

#[test]
fn a_change_to_a_held_service_is_set_apart_and_every_other_kept_in_order() {
    let (held, taken) = held_apart(
        vec![change("sonarr"), change("gluetun"), change("radarr")],
        |service| service == "gluetun",
    );
    assert_eq!(held, vec!["gluetun".to_owned()]);
    let kept: Vec<String> = taken.into_iter().map(|one| one.service).collect();
    assert_eq!(kept, vec!["sonarr".to_owned(), "radarr".to_owned()]);
}

#[test]
fn every_change_held_leaves_no_step_and_never_an_empty_list_to_name() {
    let (held, taken) = held_apart(vec![change("gluetun")], |_| true);
    assert_eq!(held, vec!["gluetun".to_owned()]);
    assert!(taken.is_empty());
}

#[tokio::test]
async fn a_fetch_over_no_step_runs_nothing_rather_than_pulling_the_whole_stack() {
    let runner = Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })));
    let mut ctx = a_context().build();
    ctx.seams.runner = Arc::clone(&runner) as Arc<dyn Runner>;
    fetched(&ctx, &[]).await;
    assert_eq!(runner.seen(), Vec::<Vec<String>>::new());
}
