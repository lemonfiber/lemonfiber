use lemonfiber_contract::Refusal;
use lemonfiber_contract::wire::{Answer, Kind, UNREPEATED};
use lemonfiber_fixtures::passwords::a_password;

use super::spawned;
use crate::signing::acting::taken_up;
use crate::signing::for_the_operator;
use crate::{guarding, presented};

const OWN: &str = "the settings are locked";

#[tokio::test]
async fn what_a_task_of_an_operation_presents_is_left_out_of_its_refusal() {
    let refused = presented::unrepeated("transfers", async {
        let presenting = spawned(async { presented::presented(&a_password()) });
        assert!(presenting.await.is_ok());
        Err(Refusal::new(Kind::Refused, a_password()))
    });
    assert_eq!(
        refused.await.err().map(|refusal| refusal.detail),
        Some(UNREPEATED.to_owned())
    );
}

#[tokio::test]
async fn what_a_task_of_an_operation_says_as_its_own_is_kept() {
    let refused = guarding::guarded("claim", b"", async {
        let said = spawned(async { guarding::own(OWN) }).await;
        Err(Refusal::new(Kind::Refused, said.unwrap_or_default()))
    });
    assert_eq!(
        refused.await.err().map(|refusal| refusal.detail),
        Some(OWN.to_owned())
    );
}

#[tokio::test]
async fn a_task_of_an_act_of_the_operator_s_takes_it_up_once_with_it() {
    let taken = for_the_operator(async {
        let first = spawned(async { taken_up() }).await;
        (first.unwrap_or_default(), taken_up())
    });
    assert_eq!(taken.await, (true, false));
}

/// What a task answers, started where this is asked.
async fn answered() -> Option<u8> {
    spawned(async { 7 }).await.ok()
}

#[tokio::test]
async fn a_task_answers_alike_outside_any_operation_and_in_one() {
    assert_eq!(answered().await, Some(7));
    let operation = presented::unrepeated("claim", async {
        assert_eq!(answered().await, Some(7));
        Ok(Answer::Reset)
    });
    let came_to = for_the_operator(guarding::guarded("claim", b"", operation)).await;
    assert_eq!(came_to, Ok(Answer::Reset));
}
