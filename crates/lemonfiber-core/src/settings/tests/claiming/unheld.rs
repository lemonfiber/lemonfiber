//! A part nothing holds back and nothing owes a proof, claimed over `owner.claim`: judged
//! by every start of it by who holds it, whatever the record says, claimed or stopped
//! again.

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{
    answering, asked_at, claiming_from, left_the_part_unclaimed, stopped_the_part, CLAIM, OWNER,
    PLUGIN, READY,
};
use crate::seed::State;
use crate::stack::compose::Action;

/// The answering plugin, its service needing nothing of the operator to start.
pub(super) fn needing_nothing() -> String {
    without_its_key(PLUGIN)
}

/// `plugin`, no service of it needing the key.
pub(super) fn without_its_key(plugin: &str) -> String {
    let plugin = plugin
        .replace("[service.env]\nPRIVATE_KEY = { secret = \"private-key\" }\n", "")
        .replace(
            "[[secret]]\nid            = \"private-key\"\nof            = \"answering\"\nwhy           = \"Opens what it answers\"\nrecorded_with = \"minted\"\n",
            "",
        );
    assert!(!plugin.contains("private-key"));
    plugin
}

/// What starting the answering service on a machine whose adapter answers over `http`
/// came to.
async fn started(
    name: &str,
    http: std::sync::Arc<lemonfiber_fixtures::http::Fake>,
) -> (
    Result<crate::model::LifecycleReport, Box<crate::error::Problem>>,
    Vec<Vec<String>>,
) {
    let machine = claiming_from(name, http, &needing_nothing());
    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;
    (started, machine.runner.seen())
}

#[tokio::test(start_paused = true)]
async fn a_part_the_record_does_not_hold_found_open_is_claimed_by_a_start_of_it() {
    let http = answering(&["ours"], &["open", "open", "ours"]);

    let (started, seen) = started("unheld-claimed", http.clone()).await;

    let claimed: Vec<State> = started
        .as_ref()
        .map(|report| {
            report
                .first
                .claimed
                .iter()
                .map(|one| one.state.clone())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(claimed, vec![State::Wired], "{started:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_the_record_does_not_hold_that_stays_open_is_stopped_again_and_refused() {
    let http = answering(&["open"], &["open"]);

    let (started, seen) = started("unheld-open", http).await;

    assert!(left_the_part_unclaimed(&started), "{started:?}");
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_the_record_does_not_hold_that_somebody_holds_is_asked_nothing_more() {
    let http = answering(&[], &["theirs"]);

    let (started, seen) = started("unheld-theirs", http.clone()).await;

    assert!(
        started.as_ref().is_ok_and(
            |report| report.first.claimed.is_empty() && report.first.unclaimed.is_empty()
        ),
        "{started:?}"
    );
    assert!(asked_at(&http, OWNER) >= 1);
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_a_seed_stopped_open_is_claimed_by_the_next_start_of_it() {
    let said = |words: &[&str]| -> Vec<Answer> {
        words
            .iter()
            .map(|one| Answer::reply(200, format!("\"{one}\"")))
            .collect()
    };
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, said(&["open", "ours"])),
        (OWNER, said(&["open"])),
    ]);
    let machine = claiming_from("unheld-seeded", http.clone(), &needing_nothing());

    let seeded = crate::app::dispatch(crate::app::Command::Seed, &machine.ctx).await;

    let Ok(crate::app::Outcome::Seed(report)) = seeded else {
        unreachable!("the seed ran to a report: {seeded:?}")
    };
    let said = serde_json::to_string(&report).unwrap_or_default();
    assert!(said.contains("so lemonfiber stops it again"), "{said}");
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);

    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    let claimed: Vec<State> = started
        .as_ref()
        .map(|report| {
            report
                .first
                .claimed
                .iter()
                .map(|one| one.state.clone())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(claimed, vec![State::Wired], "{started:?}");
    assert_eq!(asked_at(&http, CLAIM), 2);
}

#[tokio::test(start_paused = true)]
async fn a_part_the_record_says_is_lemonfibers_that_answers_open_is_claimed_by_a_start_of_it() {
    let http = answering(&["ours"], &["open", "open", "ours"]);
    let machine = claiming_from("unheld-recorded", http.clone(), &needing_nothing());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        "answering",
        crate::seed::run::owning::FIELD,
        "ours",
        machine.ctx.stamp(),
    );
    crate::seed::run::save_baseline(&machine.ctx, &baseline);

    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    let claimed: Vec<State> = started
        .as_ref()
        .map(|report| {
            report
                .first
                .claimed
                .iter()
                .map(|one| one.state.clone())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(claimed, vec![State::Wired], "{started:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_recorded_as_lemonfibers_a_seed_finds_open_is_stopped_and_claimed_by_the_next_start()
{
    let http = answering(&["ours"], &["open", "open", "open", "ours"]);
    let machine = claiming_from("unheld-drifted", http.clone(), &needing_nothing());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        "answering",
        crate::seed::run::owning::FIELD,
        "ours",
        machine.ctx.stamp(),
    );
    crate::seed::run::save_baseline(&machine.ctx, &baseline);

    let seeded = crate::app::dispatch(crate::app::Command::Seed, &machine.ctx).await;

    let Ok(crate::app::Outcome::Seed(report)) = seeded else {
        unreachable!("the seed ran to a report: {seeded:?}")
    };
    let drifted = report
        .wirings
        .iter()
        .find(|one| one.connection.ends_with(" claimed"));
    assert_eq!(
        drifted.map(|one| &one.state),
        Some(&State::Drifted),
        "{report:?}"
    );
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
    assert_eq!(asked_at(&http, CLAIM), 0);

    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &Action::Start(vec!["answering".to_owned()]),
    )
    .await;

    let claimed: Vec<State> = started
        .as_ref()
        .map(|report| {
            report
                .first
                .claimed
                .iter()
                .map(|one| one.state.clone())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(claimed, vec![State::Wired], "{started:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
}

#[tokio::test(start_paused = true)]
async fn a_part_still_taking_up_its_claim_on_a_start_of_it_is_stopped_again_unclaimed() {
    let http = answering(&["settling"], &["open", "open", "settling"]);

    let (started, seen) = started("unheld-settling", http.clone()).await;

    assert!(left_the_part_unclaimed(&started), "{started:?}");
    assert!(
        format!("{started:?}").contains("was still taking up its claim when"),
        "{started:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 1);
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_seed_says_a_part_recorded_as_lemonfibers_found_open_drifted_and_stops_nothing()
{
    let http = answering(&["ours"], &["open"]);
    let machine = claiming_from("unheld-rehearsed", http.clone(), &needing_nothing());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        "answering",
        crate::seed::run::owning::FIELD,
        "ours",
        machine.ctx.stamp(),
    );
    crate::seed::run::save_baseline(&machine.ctx, &baseline);
    let rehearsing = machine.ctx.clone().rehearsing();

    let seeded = crate::app::dispatch(crate::app::Command::Seed, &rehearsing).await;

    let Ok(crate::app::Outcome::Seed(report)) = seeded else {
        unreachable!("the seed ran to a report: {seeded:?}")
    };
    assert!(
        report
            .wirings
            .iter()
            .any(|one| matches!(one.state, State::Drifted)),
        "{report:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}
