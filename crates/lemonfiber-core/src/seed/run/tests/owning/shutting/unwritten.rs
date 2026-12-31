//! A part a seed sees open whose record cannot be written: off the household's reach before the
//! seed goes on, or the seed ends saying that it is not.

use lemonfiber_fixtures::support::refused;

use super::*;
use crate::error::codes::life::UNCLAIMED_RUNNING;
use crate::test_support::Unwritable;

/// The machine whose part says that nobody owns it, whose stops do what they do on an engine
/// where `stops` and are refused where not.
async fn unowned(name: &str, stops: bool) -> (Machine, Arc<Recording>) {
    let mut machine = Machine::asking(name).await;
    make(&machine.answering.owned, false);
    let engine = Arc::clone(&machine.engine);
    let runner = Recording::answering(Ok(spoke("")));
    let runner = Arc::new(if stops {
        runner.on("stop", move || {
            for service in [PART, ADAPTER] {
                engine.stop(service);
            }
        })
    } else {
        runner.but("stop", refused("the engine says no"))
    });
    machine.ctx.seams.runner = runner.clone();
    (machine, runner)
}

/// **A part a seed sees open is stopped where that cannot be written down**, and stays so
/// whatever it would answer next: said with why, and with what to do.
#[tokio::test(start_paused = true)]
async fn a_seed_stops_an_open_part_whose_record_cannot_be_written() {
    let (machine, runner) = unowned("unwritten-seed", true).await;
    let unwritable = Unwritable::beside(&machine.ctx);

    let seeded = crate::seed::run::seed(&machine.ctx, false).await;

    drop(unwritable);
    let said = seeded.map(|report| report.wirings).unwrap_or_default();
    assert!(runner.ran("stop"), "{said:?}");
    assert!(!machine.reached().0, "{said:?}");
    assert!(
        matches!(turned(&said, "closed to").as_slice(), [State::Failed { detail }]
            if detail.contains("could not be written down")
                && detail.contains("It was stopped")
                && detail.contains("lemonfiber up")),
        "{said:?}"
    );
}

/// **A seed that can neither write down that a part is open nor stop it ends there**, naming the
/// part, that the household reaches it, and the command that stops it.
#[tokio::test(start_paused = true)]
async fn a_seed_that_cannot_stop_an_open_part_ends_saying_the_household_reaches_it() {
    let (machine, _) = unowned("unwritten-unstopped", false).await;
    let unwritable = Unwritable::beside(&machine.ctx);

    let seeded = crate::seed::run::seed(&machine.ctx, false).await;

    drop(unwritable);
    assert!(machine.reached().0);
    let Err(problem) = seeded else {
        unreachable!("it ended well with a part anybody can own");
    };
    assert_eq!(problem.code, UNCLAIMED_RUNNING);
    assert!(
        problem.summary.contains("the household can still reach it"),
        "{problem:?}"
    );
    let detail = problem.detail.as_deref().unwrap_or_default();
    assert!(
        detail.contains("could not be written down") && detail.contains("the engine says no"),
        "{detail}"
    );
    assert!(
        problem
            .remedies
            .iter()
            .any(|one| one.detail.as_deref() == Some("lemonfiber down --service asker")),
        "{problem:?}"
    );
}

/// **A part that turns out open only once a start has settled is stopped too** where that cannot
/// be written down, and said to be.
#[tokio::test(start_paused = true)]
async fn a_start_that_settled_stops_an_open_part_whose_record_cannot_be_written() {
    let (machine, runner) = unowned("unwritten-settled", true).await;
    let unwritable = Unwritable::beside(&machine.ctx);
    let before = Containers::default();

    let first = crate::app::engine::first::answered(&machine.ctx, &before, FirstStart::default());
    let first = first.await;

    drop(unwritable);
    assert!(runner.ran("stop"), "{first:?}");
    assert!(!machine.reached().0, "{first:?}");
    assert!(
        first.unclaimed.iter().any(|one| one.service == PART),
        "{first:?}"
    );
}
