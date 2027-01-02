use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lemonfiber_contract::Refusal;
use lemonfiber_contract::wire::{Answer, Kind};

use super::{ASKS_ITSELF, AT_MOST, Asked, ENDS_WITH_ITS_ASKER, MAKES, Underway, dropped, named};

const TAKES: Duration = Duration::from_secs(20);

/// What one operation is carried out with, and how often it began and ended.
#[derive(Clone, Default)]
struct Carrying {
    underway: Underway,
    began: Arc<AtomicU32>,
    ended: Arc<AtomicU32>,
}

impl Carrying {
    /// `asked`, taking `takes` and coming to `answer`.
    async fn out(
        &self,
        asked: Asked<'_>,
        takes: Duration,
        answer: Result<Answer, Refusal>,
    ) -> Result<Answer, Refusal> {
        let (began, ended) = (Arc::clone(&self.began), Arc::clone(&self.ended));
        let answering = async move {
            began.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(takes).await;
            ended.fetch_add(1, Ordering::SeqCst);
            answer
        };
        self.underway.carried_out(asked, answering).await
    }

    fn began(&self) -> u32 {
        self.began.load(Ordering::SeqCst)
    }

    fn ended(&self) -> u32 {
        self.ended.load(Ordering::SeqCst)
    }

    fn holds(&self) -> usize {
        self.underway.making().len()
    }
}

const fn adding(body: &[u8]) -> Asked<'_> {
    Asked {
        capability: "indexer.search",
        operation: "add_indexer",
        body,
    }
}

const READING: Asked<'static> = Asked {
    capability: "indexer.search",
    operation: "applications",
    body: b"{}",
};

const SOLVING: Asked<'static> = Asked {
    capability: "indexer.proxy",
    operation: "solve",
    body: b"{}",
};

fn made(what: &str) -> Answer {
    Answer::Json(what.as_bytes().to_vec())
}

fn failed() -> Result<Answer, Refusal> {
    Err(Refusal::new(Kind::Unavailable, "it did not answer"))
}

/// Whoever asked went away after a second.
async fn given_up(asking: impl std::future::Future) {
    assert!(
        tokio::time::timeout(Duration::from_secs(1), asking)
            .await
            .is_err()
    );
}

#[test]
fn every_operation_named_here_is_one_of_a_contract() {
    let contracts = lemonfiber_contract::capabilities::all();
    let named = [MAKES, ASKS_ITSELF, ENDS_WITH_ITS_ASKER].concat();
    for (capability, operation) in &named {
        let is_one = contracts.iter().any(|contract| {
            contract.name == *capability
                && contract.operations.iter().any(|one| one.name == *operation)
        });
        assert!(is_one, "{capability} {operation}");
    }
}

#[test]
fn every_operation_has_twice_as_long_as_the_core_waits_for_it() {
    for contract in lemonfiber_contract::capabilities::all() {
        for operation in &contract.operations {
            assert!(
                operation.bounds.deadline * 2 <= AT_MOST,
                "{} {}",
                contract.name,
                operation.name
            );
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_operation_runs_to_its_end_where_its_asker_goes_away() {
    let carrying = Carrying::default();
    given_up(carrying.out(READING, TAKES, Ok(made("read")))).await;

    tokio::time::sleep(TAKES).await;

    assert_eq!(carrying.ended(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_operation_whose_answer_is_for_its_asker_alone_ends_with_it() {
    let carrying = Carrying::default();
    given_up(carrying.out(SOLVING, TAKES, Ok(made("a page")))).await;

    tokio::time::sleep(AT_MOST).await;

    assert_eq!((carrying.began(), carrying.ended()), (1, 0));
}

#[tokio::test(start_paused = true)]
async fn an_operation_nobody_ends_is_dropped_and_the_log_names_it_without_what_it_was_asked() {
    let carrying = Carrying::default();
    given_up(carrying.out(adding(b"a key"), AT_MOST * 2, Ok(made("late")))).await;
    tokio::time::sleep(AT_MOST * 2).await;
    assert_eq!((carrying.began(), carrying.ended()), (1, 0));
    assert_eq!(carrying.holds(), 0);

    let waited = carrying.out(READING, AT_MOST * 2, Ok(made("late"))).await;

    assert_eq!(waited.map_err(|refusal| refusal.kind), Err(Kind::Refused));
    assert_eq!(
        dropped(&named(adding(b"a key"))),
        "indexer.search add_indexer was dropped: it did not end within 180 seconds"
    );
}

#[tokio::test(start_paused = true)]
async fn the_same_thing_asked_again_while_it_is_made_is_made_once_and_answered_alike() {
    let carrying = Carrying::default();
    given_up(carrying.out(adding(b"one"), TAKES, Ok(made("the first")))).await;

    let again = carrying
        .out(adding(b"one"), TAKES, Ok(made("a second")))
        .await;

    assert_eq!(again, Ok(made("the first")));
    assert_eq!(carrying.began(), 1);
    assert_eq!(carrying.holds(), 0);
    let later = carrying.out(adding(b"one"), TAKES, Ok(made("later"))).await;
    assert_eq!(later, Ok(made("later")));
}

#[tokio::test(start_paused = true)]
async fn the_same_thing_asked_again_is_carried_out_where_the_first_failed() {
    let carrying = Carrying::default();

    let (first, second) = tokio::join!(
        carrying.out(adding(b"one"), TAKES, failed()),
        carrying.out(adding(b"one"), TAKES, Ok(made("the second"))),
    );

    assert_eq!((first, second), (failed(), Ok(made("the second"))));
    assert_eq!(carrying.holds(), 0);
}

/// Two members the request service holds no account for ask with the same content: each asks after
/// the other and gets what the upstream says to it.
#[tokio::test(start_paused = true)]
async fn an_ask_that_does_not_name_whose_it_is_waits_and_is_carried_out_itself() {
    let carrying = Carrying::default();
    let asking = Asked {
        capability: "request.intake",
        operation: "ask",
        body: br#"{"member":null}"#,
    };
    let started = tokio::time::Instant::now();

    let (first, second) = tokio::join!(
        carrying.out(asking, TAKES, Ok(made("the first"))),
        carrying.out(asking, TAKES, Ok(made("the second"))),
    );

    assert_eq!(
        (first, second),
        (Ok(made("the first")), Ok(made("the second")))
    );
    assert_eq!(started.elapsed(), TAKES * 2);
    assert_eq!(carrying.holds(), 0);
}

#[tokio::test(start_paused = true)]
async fn other_things_and_what_is_only_read_wait_for_nothing() {
    let carrying = Carrying::default();
    let started = tokio::time::Instant::now();

    let _ = tokio::join!(
        carrying.out(adding(b"one"), TAKES, Ok(made("one"))),
        carrying.out(adding(b"two"), TAKES, Ok(made("two"))),
        carrying.out(READING, TAKES, Ok(made("read"))),
        carrying.out(READING, TAKES, Ok(made("read"))),
    );

    assert_eq!(carrying.began(), 4);
    assert_eq!(started.elapsed(), TAKES);
}

/// Whoever waited for the first went away before it failed: nothing is made for them.
#[tokio::test(start_paused = true)]
async fn what_nobody_waits_for_any_more_is_not_begun() {
    let carrying = Carrying::default();
    given_up(carrying.out(adding(b"one"), TAKES, failed())).await;
    given_up(carrying.out(adding(b"one"), TAKES, Ok(made("a second")))).await;

    tokio::time::sleep(AT_MOST).await;

    assert_eq!(carrying.began(), 1);
}

/// An adapter that panics at an operation answers a refusal, and the next is carried out.
#[tokio::test(start_paused = true)]
async fn an_operation_that_was_stopped_at_is_refused_and_keeps_nothing_waiting() {
    let carrying = Carrying::default();
    let stopping = async {
        assert_eq!(carrying_nothing(), 1, "the adapter stops here");
        Ok(made("never"))
    };

    let stopped = carrying
        .underway
        .carried_out(adding(b"one"), stopping)
        .await;

    assert_eq!(stopped.map_err(|refusal| refusal.kind), Err(Kind::Refused));
    assert_eq!(carrying.holds(), 0);
}

const fn carrying_nothing() -> u32 {
    0
}
