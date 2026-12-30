//! A seed's claim that leaves its part held by nobody it trusts: stopped again, unless the
//! part's adapter says lemonfiber or somebody else holds it.

use lemonfiber_fixtures::support::{Keyed, Recording};

use super::*;
use crate::ports::process::Output;

/// A context reaching the claimer over `http`, its stack in `project`, running programs as
/// `runner` does.
fn closing_ctx(
    project: &std::path::Path,
    http: Arc<Fake>,
    runner: Arc<dyn crate::ports::process::Runner>,
) -> Ctx {
    keyed_ctx(project, http, runner, true)
}

/// As [`closing_ctx`], the adapter holding the key it is asked with only where `keyed`.
fn keyed_ctx(
    project: &std::path::Path,
    http: Arc<Fake>,
    runner: Arc<dyn crate::ports::process::Runner>,
    keyed: bool,
) -> Ctx {
    let env = project.join(".env");
    assert!(std::fs::write(&env, "").is_ok());
    let ctx = crate::test_support::contracted_context(project, SERVICE, keyed)
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .runner(runner)
        .build()
        .with_http(http);
    minted_for_every_part(&ctx, MINTED);
    ctx
}

/// A runner every program it runs answers as done.
fn done() -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })))
}

/// How the part stands after one seed over `http`, and what was run.
async fn seeded(name: &str, http: Arc<Fake>) -> (Vec<crate::seed::Wiring>, Vec<Vec<String>>) {
    seeded_over(name, http, &mut Baseline::new()).await
}

/// As [`seeded`], over `baseline`.
async fn seeded_over(
    name: &str,
    http: Arc<Fake>,
    baseline: &mut Baseline,
) -> (Vec<crate::seed::Wiring>, Vec<Vec<String>>) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let runner = done();
    let ctx = closing_ctx(&project, http, runner.clone());
    let wirings = owned_over(&project, &ctx, baseline).await;
    (wirings, runner.seen())
}

/// How the part stands after one seed of the project at `project` over `baseline`, run
/// as `ctx` runs it.
async fn owned_over(
    project: &std::path::Path,
    ctx: &Ctx,
    baseline: &mut Baseline,
) -> Vec<crate::seed::Wiring> {
    owned_leaving(project, ctx, baseline).await.0
}

/// As [`owned_over`], with each service a stop left running.
async fn owned_leaving(
    project: &std::path::Path,
    ctx: &Ctx,
    baseline: &mut Baseline,
) -> (Vec<crate::seed::Wiring>, Vec<crate::model::Unstopped>) {
    let (wirings, shut) = super::super::super::owning::owned(
        ctx,
        &beside(project, &first_party(PLUGIN)),
        &[claimer()],
        baseline,
    )
    .await;
    (wirings, shut.left)
}

/// The state of the one claim in `wirings`.
fn the_state(wirings: &[crate::seed::Wiring]) -> Option<&crate::seed::State> {
    match wirings {
        [one] => Some(&one.state),
        _ => None,
    }
}

/// Whether `state` says the part was stopped again because neither lemonfiber nor somebody
/// else holds it, as `why` says.
fn stopped_saying(state: Option<&crate::seed::State>, why: &str) -> bool {
    matches!(state, Some(crate::seed::State::Failed { detail })
        if detail.contains("nothing says lemonfiber or somebody else holds") && detail.contains(why))
}

/// Whether any of `seen` stops the part.
fn stopped_the_part(seen: &[Vec<String>]) -> bool {
    seen.iter().any(|argv| {
        argv.iter().any(|word| word == "stop") && argv.iter().any(|word| word == SERVICE)
    })
}

#[tokio::test(start_paused = true)]
async fn a_claim_held_at_once_that_settles_open_stops_the_part_again() {
    let http = Fake::by_path(vec![(CLAIM, holding("open")), (OWNER, holding("open"))]);

    let (wirings, seen) = seeded("owning-closing-held-open", http).await;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state,
            crate::seed::State::Failed { detail }
                if detail.contains("nothing says lemonfiber or somebody else holds"))),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_claim_taken_on_restart_that_leaves_the_part_open_stops_it_again() {
    let http = Fake::by_path(vec![
        (CLAIM, holding("on-restart")),
        (OWNER, holding("open")),
    ]);

    let (wirings, seen) = seeded("owning-closing-restarted-open", http).await;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state,
            crate::seed::State::Failed { detail }
                if detail.contains("nothing says lemonfiber or somebody else holds"))),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_refused_claim_stops_a_part_nobody_holds_and_leaves_one_somebody_else_holds() {
    let http = Fake::by_path(vec![
        (CLAIM, Answer::reply(403, "no")),
        (OWNER, holding("open")),
    ]);

    let (wirings, seen) = seeded("owning-closing-refused-open", http).await;

    assert!(
        wirings
            .first()
            .is_some_and(|one| !matches!(one.state, crate::seed::State::Wired)),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");

    let http = Fake::by_path_in_turn(vec![
        (CLAIM, vec![Answer::reply(403, "no")]),
        (OWNER, vec![holding("open"), holding("theirs")]),
    ]);

    let (wirings, seen) = seeded("owning-closing-refused-theirs", http).await;

    assert!(
        matches!(
            the_state(&wirings),
            Some(crate::seed::State::Refused { .. })
        ),
        "{wirings:?}"
    );
    assert!(!stopped_the_part(&seen), "{seen:?}");

    let http = Fake::by_path_in_turn(vec![
        (CLAIM, vec![Answer::reply(403, "no")]),
        (OWNER, vec![holding("open"), holding("ours")]),
    ]);

    let (wirings, seen) = seeded("owning-closing-refused-ours", http).await;

    assert_eq!(
        the_state(&wirings),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_stop_fails_is_said_still_running_and_why() {
    let http = Fake::by_path(vec![(CLAIM, holding("open")), (OWNER, holding("open"))]);
    let runner = Keyed::answering(
        vec![(
            "stop",
            Ok(Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "it would not stop".to_owned(),
            }),
        )],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    );

    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-closing-unstopped");
    let ctx = closing_ctx(&project, http, runner.clone());

    let (wirings, left) = owned_leaving(&project, &ctx, &mut Baseline::new()).await;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state,
            crate::seed::State::Failed { detail }
                if detail.contains("so lemonfiber stops it again, which failed: "))),
        "{wirings:?}"
    );
    assert!(
        left.iter()
            .map(|one| (
                one.service.as_str(),
                one.because.contains("it would not stop")
            ))
            .eq([(SERVICE, true)]),
        "{left:?}"
    );
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_claim_that_stays_settling_stops_the_part_again() {
    let http = Fake::by_path(vec![
        (CLAIM, holding("settling")),
        (OWNER, holding("settling")),
    ]);

    let (wirings, seen) = seeded("owning-closing-settling", http).await;

    assert!(
        stopped_saying(the_state(&wirings), "still taking up its claim"),
        "{wirings:?}"
    );
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_cannot_be_asked_is_said_unknown_and_stopped_again() {
    let http = Fake::by_path(vec![(CLAIM, holding("ours")), (OWNER, holding("ours"))]);
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-closing-unasked");
    let runner = done();
    let ctx = keyed_ctx(&project, http.clone(), runner.clone(), false);

    let wirings = owned_over(&project, &ctx, &mut Baseline::new()).await;

    assert!(
        stopped_saying(the_state(&wirings), "who holds it is not known"),
        "{wirings:?}"
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_and_found_open_is_said_drifted_and_stopped_again() {
    let http = Fake::by_path(vec![(OWNER, holding("open"))]);

    let (wirings, seen) =
        seeded_over("owning-closing-drifted", http.clone(), &mut recorded()).await;

    let drifted = wirings.first();
    assert_eq!(
        drifted.map(|one| &one.state),
        Some(&crate::seed::State::Drifted),
        "{wirings:?}"
    );
    assert!(
        drifted.is_some_and(|one| matches!(&one.severity,
            crate::seed::Severity::Warning { breakage, .. }
                if breakage.contains("so lemonfiber stops it again"))),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(stopped_the_part(&seen), "{seen:?}");
}

/// Whether `state` says who holds the part could not be checked, and that it is left as
/// lemonfiber's record says.
fn unchecked(state: Option<&crate::seed::State>) -> bool {
    matches!(state, Some(crate::seed::State::Failed { detail })
        if detail.contains("could not be checked")
            && !detail.contains("so lemonfiber stops it again"))
}

#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_whose_adapter_cannot_say_who_holds_it_is_left_as_it_is() {
    let http = Fake::by_path(vec![(OWNER, Answer::reply(500, "no"))]);
    let mut baseline = recorded();

    let (wirings, seen) = seeded_over("owning-closing-recorded-unsure", http, &mut baseline).await;

    assert!(unchecked(the_state(&wirings)), "{wirings:?}");
    assert!(!stopped_the_part(&seen), "{seen:?}");
    assert_eq!(kept_as(&baseline), Some("ours"));
}

#[tokio::test(start_paused = true)]
async fn a_part_not_recorded_claimed_whose_adapter_cannot_say_who_holds_it_is_stopped_again() {
    let http = Fake::by_path(vec![(OWNER, Answer::reply(500, "no"))]);

    let (wirings, seen) = seeded_over(
        "owning-closing-unrecorded-unsure",
        http,
        &mut Baseline::new(),
    )
    .await;

    assert!(stopped_saying(the_state(&wirings), ""), "{wirings:?}");
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_and_still_held_is_left_running() {
    let http = Fake::by_path(vec![(OWNER, holding("ours"))]);

    let (wirings, seen) = seeded_over("owning-closing-recorded-held", http, &mut recorded()).await;

    assert_eq!(
        the_state(&wirings),
        Some(&crate::seed::State::AlreadyWired),
        "{wirings:?}"
    );
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

/// What a reset of the project at `project` came to, run as `ctx` runs it, confirmed
/// where `confirm`, the part recorded as claimed, `records` keeping what the reset came
/// to, with each service a stop left running.
async fn put_back_into(
    project: &std::path::Path,
    ctx: &Ctx,
    confirm: bool,
    records: &mut Baseline,
) -> (Vec<crate::seed::Wiring>, Vec<crate::model::Unstopped>) {
    put_back_from(project, ctx, (confirm, &recorded()), records).await
}

/// As [`put_back_into`], the part recorded as `baseline` records it.
async fn put_back_from(
    project: &std::path::Path,
    ctx: &Ctx,
    (confirm, baseline): (bool, &Baseline),
    records: &mut Baseline,
) -> (Vec<crate::seed::Wiring>, Vec<crate::model::Unstopped>) {
    super::super::super::owning::put_back(
        ctx,
        (&beside(project, &first_party(PLUGIN)), &[claimer()]),
        (baseline, records, ctx.stamp()),
        confirm,
    )
    .await
}

/// The part recorded as claimed and then found not to be lemonfiber's.
fn not_ours() -> Baseline {
    let mut baseline = Baseline::new();
    baseline.record(
        SERVICE,
        super::super::super::owning::FIELD,
        "not-ours",
        Instant::from_seconds(1_792_886_400),
    );
    baseline
}

#[tokio::test(start_paused = true)]
async fn a_reset_whose_adapter_cannot_be_asked_leaves_a_part_it_holds_and_stops_one_it_does_not() {
    for (name, baseline, stops) in [
        ("owning-closing-reset-unasked-ours", recorded(), false),
        ("owning-closing-reset-unasked-not-ours", not_ours(), true),
    ] {
        let http = Fake::by_path(vec![(OWNER, holding("ours"))]);
        let project = lemonfiber_fixtures::scratch::Scratch::new(name);
        let runner = done();
        let ctx = keyed_ctx(&project, http, runner.clone(), false);
        let mut records = baseline.clone();

        let (previewed, _) = put_back_from(&project, &ctx, (false, &baseline), &mut records).await;

        assert!(
            matches!(the_state(&previewed), Some(crate::seed::State::Failed { detail })
                if !detail.contains("nothing says lemonfiber or somebody else holds")),
            "{name}: {previewed:?}"
        );
        assert!(!stopped_the_part(&runner.seen()), "{name}");

        let (reset, _) = put_back_from(&project, &ctx, (true, &baseline), &mut records).await;

        let seen = runner.seen();
        assert_eq!(stopped_the_part(&seen), stops, "{name}: {seen:?}");
        if stops {
            assert!(
                stopped_saying(the_state(&reset), "who holds it is not known"),
                "{name}: {reset:?}"
            );
        } else {
            assert!(unchecked(the_state(&reset)), "{name}: {reset:?}");
            assert_eq!(kept_as(&records), Some("ours"), "{name}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_reset_whose_adapter_cannot_say_who_holds_the_part_leaves_it_where_lemonfiber_holds_it() {
    for (name, baseline, stops) in [
        ("owning-closing-reset-unsure", recorded(), false),
        ("owning-closing-reset-unsure-not-ours", not_ours(), true),
    ] {
        let http = Fake::by_path(vec![(OWNER, Answer::reply(500, "no"))]);
        let project = lemonfiber_fixtures::scratch::Scratch::new(name);
        let runner = done();
        let ctx = closing_ctx(&project, http.clone(), runner.clone());
        let mut records = baseline.clone();

        let (previewed, _) = put_back_from(&project, &ctx, (false, &baseline), &mut records).await;

        assert!(
            matches!(the_state(&previewed), Some(crate::seed::State::Failed { detail })
                if detail.contains("could not be checked") != stops),
            "{name}: {previewed:?}"
        );
        assert!(!stopped_the_part(&runner.seen()), "{name}");
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        assert_eq!(kept_as(&records), kept_as(&baseline), "{name}");

        let (reset, _) = put_back_from(&project, &ctx, (true, &baseline), &mut records).await;

        let seen = runner.seen();
        assert_eq!(stopped_the_part(&seen), stops, "{name}: {seen:?}");
        if stops {
            assert!(stopped_saying(the_state(&reset), ""), "{name}: {reset:?}");
            assert_eq!(kept_as(&records), Some("not-ours"), "{name}");
        } else {
            assert!(unchecked(the_state(&reset)), "{name}: {reset:?}");
            assert_eq!(kept_as(&records), Some("ours"), "{name}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_reset_that_finds_a_part_lemonfiber_holds_again_records_it_so() {
    let http = Fake::by_path(vec![(OWNER, holding("ours"))]);
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-closing-reset-ours-again");
    let runner = done();
    let ctx = closing_ctx(&project, http, runner.clone());
    let mut records = not_ours();

    let (reset, _) = put_back_from(&project, &ctx, (true, &not_ours()), &mut records).await;

    assert!(reset.is_empty(), "{reset:?}");
    assert_eq!(kept_as(&records), Some("ours"));
    assert!(!stopped_the_part(&runner.seen()));
}

/// What the record keeps of the part in `baseline`.
fn kept_as(baseline: &Baseline) -> Option<&str> {
    baseline.expected(SERVICE, super::super::super::owning::FIELD)
}

/// A runner every stop it is asked fails, and every other program it runs answers as done.
fn stopping_fails() -> Arc<Keyed> {
    Keyed::answering(
        vec![(
            "stop",
            Ok(Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "it would not stop".to_owned(),
            }),
        )],
        Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }),
    )
}

#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_that_no_code_guards_found_open_is_kept_as_not_lemonfibers() {
    let http = Fake::by_path(vec![(OWNER, holding("open"))]);
    let mut baseline = recorded();

    let (_, seen) = seeded_over("owning-closing-not-ours", http, &mut baseline).await;

    assert_eq!(kept_as(&baseline), Some("not-ours"));
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_reset_that_cannot_claim_a_part_back_stops_it_and_keeps_it_as_not_lemonfibers() {
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("open"))]);
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-closing-reset-open");
    let runner = done();
    let ctx = closing_ctx(&project, http, runner.clone());
    let mut records = recorded();

    let (reset, left) = put_back_into(&project, &ctx, true, &mut records).await;

    assert!(
        stopped_saying(the_state(&reset), "anybody may still take it"),
        "{reset:?}"
    );
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(kept_as(&records), Some("not-ours"));
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_reset_whose_stop_fails_says_each_service_it_left_running() {
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("open"))]);
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-closing-reset-unstopped");
    let runner = stopping_fails();
    let ctx = closing_ctx(&project, http, runner.clone());

    let (reset, left) = put_back_into(&project, &ctx, true, &mut recorded()).await;

    assert!(
        stopped_saying(the_state(&reset), "which failed: "),
        "{reset:?}"
    );
    assert!(
        left.iter()
            .map(|one| (
                one.service.as_str(),
                one.because.contains("it would not stop")
            ))
            .eq([(SERVICE, true)]),
        "{left:?}"
    );
    let seen = runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

/// How a part recorded claimed stands after a seed on a machine whose engine is `engine`, with
/// what the seed asked it.
async fn seeded_beside(
    name: &str,
    engine: crate::test_support::Reporting,
    answer: Answer,
) -> (Vec<crate::seed::Wiring>, Baseline, usize, Vec<Vec<String>>) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let http = Fake::by_path(vec![(OWNER, answer)]);
    let runner = done();
    let mut ctx = closing_ctx(&project, http.clone(), runner.clone());
    ctx.seams.engine = Arc::new(engine);
    let mut baseline = recorded();
    let wirings = owned_over(&project, &ctx, &mut baseline).await;
    (wirings, baseline, asked_at(&http, OWNER), runner.seen())
}

/// A part lemonfiber claimed and that does not run is named as such and asked nothing, its
/// record as it was and nothing failed for it.
#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_that_does_not_run_is_not_asked_and_fails_nothing() {
    let nothing = crate::test_support::contracted_engine(&[]);

    let (wirings, baseline, asked, seen) =
        seeded_beside("owning-closing-stopped", nothing, holding("theirs")).await;

    assert!(
        matches!(the_state(&wirings), Some(state @ crate::seed::State::NotRunning { reason })
            if state.is_settled() && reason.contains("is not running, so who holds it was not asked")),
        "{wirings:?}"
    );
    assert_eq!((asked, kept_as(&baseline)), (0, Some("ours")));
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

/// Where the engine does not say whether it runs, it is one that could not be checked, and the
/// seed fails for it.
#[tokio::test(start_paused = true)]
async fn a_part_recorded_claimed_the_engine_says_nothing_of_could_not_be_checked() {
    let silent = crate::test_support::contracted_engine(&[SERVICE])
        .refusing(&[lemonfiber_fixtures::support::Question::List]);

    let (wirings, baseline, _, seen) =
        seeded_beside("owning-closing-unlisted", silent, Answer::reply(500, "no")).await;

    assert!(unchecked(the_state(&wirings)), "{wirings:?}");
    assert_eq!(kept_as(&baseline), Some("ours"));
    assert!(!stopped_the_part(&seen), "{seen:?}");
}
