//! A start whose question about a fence's rules needs an image the engine could not fetch:
//! asked again a bounded number of times, once in the whole start, then refused.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::proving::Proving;

use super::{asked, form, up, Machine, FENCED};
use crate::config::{Reaching, REACH_REGISTRY_KEY};
use crate::error::codes::life::PULL_THROTTLED;
use crate::error::codes::stack::{FENCE_UNHELD, SERVICE_UNFENCED};
use crate::error::Code;
use crate::ports::program::{Ran, Unran};
use crate::stack::compose::Action;

/// What the engine said where the registry ended the connection a layer came over.
const CUT_OFF: &str = "Docker stream error: failed to copy: httpReadSeeker: failed open: failed to do request: Get \"https://ghcr.io/v2/lemonfiber/fence/blobs/sha256:9e1d\": EOF";

/// What the engine says of a registry's rate limit.
const LIMITED: &str = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";

/// The engine could not fetch the fence's image, saying `reason`.
fn unfetched(reason: &str) -> Result<Ran, Unran> {
    Err(Unran::Unfetched {
        reason: reason.to_owned(),
    })
}

/// `machine` telling what it waits for to what is answered.
fn listened(machine: &mut Machine) -> Arc<Heard> {
    let heard = Arc::new(Heard::default());
    machine.ctx.narrator = heard.clone();
    heard
}

/// How many waits before another try `heard` was told of.
fn waits(heard: &Heard) -> usize {
    heard
        .said()
        .iter()
        .filter(|said| said.contains("tries again"))
        .count()
}

/// The code of a refusal, and of what is beneath it.
fn codes(refused: Option<Box<crate::error::Problem>>) -> (Option<Code>, Option<Code>) {
    let code = refused.as_ref().map(|problem| problem.code);
    let cause = refused.and_then(|problem| problem.cause);
    (code, cause.map(|cause| cause.code))
}

#[tokio::test(start_paused = true)]
async fn a_start_whose_fence_is_fetched_on_the_second_try_goes_on() {
    let program = Proving::beginning(
        vec![unfetched(CUT_OFF)],
        vec![
            ("nftables", Proving::exited(0, "held\n")),
            ("addresses", Proving::exited(0, "192.168.65.254\n")),
        ],
        Proving::exited(0, ""),
    );
    let mut machine = Machine::running("unfetched-once", &[FENCED], &program);
    let heard = listened(&mut machine);

    let refused = asked(&machine.ctx, up()).await.err();

    assert_ne!(codes(refused).0, Some(FENCE_UNHELD));
    assert!(machine.changed());
    assert_eq!(waits(&heard), 1, "{:?}", heard.said());
}

#[tokio::test(start_paused = true)]
async fn a_start_whose_fence_no_try_fetches_is_refused_in_the_engines_words() {
    for (name, reason, cause) in [
        ("unfetched-cut", CUT_OFF, None),
        ("unfetched-limited", LIMITED, Some(PULL_THROTTLED)),
    ] {
        let program = Proving::answering(unfetched(reason));
        let mut machine = Machine::running(name, &[FENCED], &program);
        let heard = listened(&mut machine);

        let refused = asked(&machine.ctx, up()).await.err();

        assert!(
            refused
                .as_ref()
                .and_then(|problem| problem.detail.as_deref())
                .is_some_and(|said| said.contains(reason)),
            "{refused:?}"
        );
        assert_eq!(codes(refused), (Some(FENCE_UNHELD), cause));
        assert_eq!(program.asked().len(), 4, "{name}");
        assert_eq!(waits(&heard), 3, "{name}");
        assert!(!machine.changed(), "{name}");

        let _ = asked(&machine.ctx, up()).await;
        assert_eq!(waits(&heard), 6, "{name}: another start waits again");
    }
}

/// Every question a start asks the fence's image waits for it once between them, and the
/// refusal of the service it names carries the rate limit.
#[tokio::test(start_paused = true)]
async fn a_start_naming_a_service_waits_once_for_every_question_it_asks() {
    let program = Proving::answering(unfetched(LIMITED));
    let mut machine = Machine::running("unfetched-named", &[], &program);
    let heard = listened(&mut machine);
    let start = Action::Start(vec![FENCED.to_owned()]);

    let refused = Box::pin(crate::app::engine::lifecycle(&machine.ctx, &form(), &start))
        .await
        .err();

    assert_eq!(
        codes(refused),
        (Some(SERVICE_UNFENCED), Some(PULL_THROTTLED))
    );
    assert!(program.asked().len() >= 4, "{:?}", program.asked());
    assert_eq!(waits(&heard), 3, "{:?}", heard.said());
}

#[tokio::test(start_paused = true)]
async fn a_start_that_may_reach_no_registry_fetches_nothing_and_waits_for_nothing() {
    let program = Proving::answering(Err(Unran::NoImage {
        image: "the fence's".to_owned(),
    }));
    let mut machine = Machine::running("unfetched-offline", &[FENCED], &program);
    machine.ctx.settings.reaching = Reaching::without(REACH_REGISTRY_KEY);
    let heard = listened(&mut machine);

    let refused = asked(&machine.ctx, up()).await.err();

    assert_eq!(codes(refused), (Some(FENCE_UNHELD), None));
    assert_eq!(
        program
            .asked()
            .iter()
            .map(|run| run.pull)
            .collect::<Vec<_>>(),
        [false]
    );
    assert_eq!(waits(&heard), 0, "{:?}", heard.said());
}
