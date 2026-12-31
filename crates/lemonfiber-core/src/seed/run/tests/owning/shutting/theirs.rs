//! A part that turns out to be somebody else's: who holds it opens it to nobody and closes it to
//! nobody.

use super::*;
use crate::seed::run::owning::unsure;

/// The machine whose part is claimed over `owner.claim`, held by lemonfiber and open.
async fn claimed(name: &str) -> Machine {
    Machine::open(name, ("owner.claim", "owner.claim@1")).await
}

/// **A part that was open and answers that somebody else holds it stays open, by its port and by
/// its name**, over a start, a seed and a reset: its operator most likely changed its password, and
/// nobody can become its first owner any more. That lemonfiber no longer signs in to it is said.
#[tokio::test(start_paused = true)]
async fn a_part_somebody_else_came_to_hold_stays_open_to_the_household() {
    let machine = claimed("theirs-open").await;
    make(&machine.answering.theirs, true);

    for by in ["a start", "a second start", "a seed", "a reset"] {
        match by {
            "a seed" => {
                let seeded = crate::seed::run::seed(&machine.ctx, false).await;
                let said = seeded.map(|report| report.wirings).unwrap_or_default();
                assert!(
                    said.iter()
                        .any(|one| matches!(&one.state, State::Refused { reason }
                        if reason.contains("does not sign in to it"))),
                    "{said:?}"
                );
            }
            "a reset" => {
                let _ = crate::seed::run::reset_connections(&machine.ctx, true).await;
                let unopened = unopened_now(&machine.ctx);
                let _ = settled(&machine.ctx, &unopened).await;
            }
            _ => {
                let _ = machine.started().await;
            }
        }
        assert_eq!(machine.reached(), (true, true), "{by}");
        assert_eq!(machine.stands().await, Some(Ownerless::SignedOut), "{by}");
    }
}

/// **One left open closes as soon as it says that nobody owns it**, before anybody claims it.
#[tokio::test(start_paused = true)]
async fn a_part_left_open_closes_once_nobody_owns_it() {
    let machine = claimed("theirs-emptied").await;
    make(&machine.answering.theirs, true);
    let _ = machine.started().await;
    make(&machine.answering.theirs, false);
    make(&machine.answering.owned, false);

    let (closed, _) = shut(&machine.ctx, &|_| false).await;

    assert_eq!(machine.reached(), (false, false), "{closed:?}");
    assert_eq!(turned(&closed, "closed to"), [&State::Wired]);
    assert_eq!(machine.stands().await, Some(Ownerless::Closed));
}

/// **A closed part stays closed when it answers that somebody else holds it, and is said to be
/// somebody else's**, never as one whoever signs in first becomes the owner of: one a restore
/// forgot the holder of, and one recorded as nobody's.
#[tokio::test(start_paused = true)]
async fn a_closed_part_that_is_somebody_elses_stays_closed_and_is_said_so() {
    for by in ["a-restore", "nobodys"] {
        let machine = claimed(&format!("theirs-{by}")).await;
        if by == "a-restore" {
            let forgetting = unrestoring(&machine.ctx, None).ok().flatten();
            assert!(forgetting.is_some_and(|one| one.done().is_ok()));
        } else {
            machine.record("not-ours");
        }
        make(&machine.answering.theirs, true);

        let first = machine.started().await;

        assert_eq!(machine.reached(), (false, false), "{by}: {first:?}");
        assert_eq!(machine.stands().await, Some(Ownerless::Elsewhere), "{by}");
        let named = first.unowned.iter().find(|one| one.service == PART);
        assert!(
            named.is_some_and(|one| !one.why.contains("becomes its owner")
                && one.remedy.detail.as_deref() == Some("lemonfiber seed")),
            "{by}: {named:?}"
        );
        let said = unsure(&machine.ctx).await;
        assert!(
            matches!(said.as_slice(), [one] if matches!(&one.state, State::Refused { reason }
                if reason.contains("Somebody else holds"))),
            "{by}: {said:?}"
        );
    }
}

/// A part that owes a proof is closed as every other is, once nobody owns it.
#[tokio::test(start_paused = true)]
async fn a_part_owing_a_proof_that_lost_its_owner_is_closed() {
    let machine = claimed("owing-lost").await;
    let mut register = crate::plugin::Register::empty();
    for one in crate::app::plugins::read_or_empty(&machine.ctx).installed() {
        let mut one = one.clone();
        if one.services.iter().any(|placed| placed.service == PART) {
            one.owed.push(crate::plugin::speaking(ADAPTER).proof);
        }
        assert!(register.record(one).is_ok());
    }
    let kept = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    make(&machine.answering.owned, false);

    let (closed, _) = shut(&machine.ctx, &|_| false).await;

    assert_eq!(machine.reached(), (false, false), "{closed:?}");
    assert!(unopened_now(&machine.ctx).contains(PART));
}

/// **An engine that does not say what runs closes nothing in silence**: each closed part is said
/// to be one nobody can tell of.
#[tokio::test(start_paused = true)]
async fn a_closed_part_is_said_where_the_engine_does_not_list_what_runs() {
    let mut machine = claimed("unlisted").await;
    machine.record("not-ours");
    let closed = settled(&machine.ctx, &unopened_now(&machine.ctx)).await;
    assert_eq!(machine.reached(), (false, false), "{closed:?}");
    machine.ctx.seams.engine = Arc::new(crate::test_support::Reporting::absent());

    let said = settled(&machine.ctx, &unopened_now(&machine.ctx)).await;

    let mut named = said.iter().filter(|one| one.connection.starts_with(PART));
    assert!(
        named.any(|one| one.connection.ends_with("closed to the household")
            && matches!(one.state, State::Failed { .. })),
        "{said:?}"
    );
}

/// A seed that cannot read the record of who holds what hands the proxy no name of a part, though
/// it finds the part held.
#[tokio::test(start_paused = true)]
async fn a_seed_that_cannot_read_the_record_hands_the_proxy_no_name() {
    let machine = claimed("unread-record").await;
    let kept = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::BASELINE);
    assert!(std::fs::write(kept.unwrap_or_default(), "{").is_ok());
    make(&machine.answering.early, false);

    let _ = crate::seed::run::seed(&machine.ctx, false).await;

    assert!(!holds(&machine.answering.early));
    assert!(!machine.reached().1);
}

/// **A closed part somebody else holds that the household still reaches is said to be reachable**,
/// not kept closed, until a start closes it.
#[tokio::test(start_paused = true)]
async fn a_closed_part_that_is_somebody_elses_and_still_served_is_said_to_be_reachable() {
    use crate::seed::run::owning::{ELSEWHERE, FIELD};
    let machine = claimed("theirs-served").await;
    let (mut baseline, _) = crate::seed::run::load_baseline(&machine.ctx).starting();
    for (field, value) in [(FIELD, "not-ours"), (ELSEWHERE, "somebody-else")] {
        baseline.record(PART, field, value, machine.ctx.stamp());
    }
    crate::seed::run::save_baseline(&machine.ctx, &baseline);

    assert!(machine.reached().1);
    assert_eq!(machine.stands().await, Some(Ownerless::Reachable));
}

/// A closed part that does not run is not said to be reached by a name the proxy does not answer
/// for.
#[tokio::test(start_paused = true)]
async fn a_closed_part_that_does_not_run_is_not_said_to_be_reached_by_its_name() {
    let machine = claimed("theirs-stopped").await;
    machine.record("not-ours");
    machine.up().await;
    make(&machine.answering.proxy, Answers::Never);
    machine.engine.stop(PART);

    let said = settled(&machine.ctx, &unopened_now(&machine.ctx)).await;

    assert!(turned(&said, "closed to").is_empty(), "{said:?}");
}
