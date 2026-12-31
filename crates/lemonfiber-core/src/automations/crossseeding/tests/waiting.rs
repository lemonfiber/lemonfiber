use super::*;

#[tokio::test]
async fn the_test_runs_by_itself_and_again_only_while_it_does_not_hold() {
    let project = Scratch::new("cross-seed-by-itself");
    let http = tool(&accepted());
    let mut ctx = machine(&project, http.clone());
    let tested = || {
        http.requests()
            .iter()
            .filter(|sent| sent.url.ends_with(TEST_MATCH))
            .count()
    };

    ctx.dry_run = true;
    crate::automations::tested(&ctx, false).await;
    assert_eq!(tested(), 0);

    ctx.dry_run = false;
    crate::automations::tested(&ctx, true).await;
    assert_eq!(tested(), 1);
    assert_eq!(super::super::proof(&ctx).state, ProofState::Working);
    crate::automations::tested(&ctx, true).await;
    assert_eq!(tested(), 1);
    crate::automations::tested(&ctx, false).await;
    assert_eq!(tested(), 2);
}

#[test]
fn a_search_that_missed_is_waited_on_twice_as_long_each_time_from_an_hour_to_a_day() {
    let hours = |missed: u32| {
        super::super::Tries {
            missed,
            ..super::super::Tries::default()
        }
        .wait()
            / 3_600
    };

    assert_eq!(
        [0, 1, 2, 3, 4, 5, 6, 90].map(hours),
        [0, 1, 2, 4, 8, 16, 24, 24]
    );
}

#[tokio::test]
async fn an_item_no_indexer_answers_is_followed_by_another_only_once_the_wait_is_over() {
    let project = Scratch::new("cross-seed-waits");
    let unmatched = answered(&json!({ "state": "unmatched", "item": "Sintel" }));
    let http = tool_but(TEST_MATCH, unmatched);
    let ctx = machine(&project, http.clone());
    let turns = || {
        http.requests()
            .iter()
            .filter(|sent| sent.url.ends_with(TEST_MATCH))
            .filter_map(|sent| sent.body.clone())
            .collect::<Vec<_>>()
    };
    let tries = || {
        super::super::kept::beside::<super::super::Kept>(&ctx, crate::config::paths::CROSS_SEED)
            .tries
    };
    let hours_on = |hours: u64| {
        super::super::kept::amend_beside(
            &ctx,
            crate::config::paths::CROSS_SEED,
            |kept: &mut super::super::Kept| kept.tries.last -= hours * 3_600,
        );
    };

    crate::automations::tested(&ctx, true).await;
    crate::automations::tested(&ctx, true).await;
    assert_eq!(turns(), [r#"{"turn":0}"#]);
    hours_on(1);
    crate::automations::tested(&ctx, true).await;
    hours_on(1);
    crate::automations::tested(&ctx, true).await;
    assert_eq!(turns(), [r#"{"turn":0}"#, r#"{"turn":1}"#]);
    assert_eq!(tries().missed, 2);

    assert_eq!(proved(&ctx).await.proof.state, ProofState::Unproven);
    assert_eq!(turns().len(), 3);
    assert_eq!(tries().missed, 1);
}

#[tokio::test]
async fn a_credential_cured_while_the_search_waits_is_seen_at_the_next_wake_with_no_search() {
    let project = Scratch::new("cross-seed-cured");
    let unmatched = answered(&json!({ "state": "unmatched", "item": "Sintel" }));
    let ctx = machine(&project, tool_but(TEST_MATCH, unmatched));
    crate::automations::tested(&ctx, true).await;

    let refusing = tool(&refused());
    let ctx = ctx.with_http(refusing.clone());
    crate::automations::tested(&ctx, true).await;
    let why = super::super::proof(&ctx).why.unwrap_or_default();
    assert!(why.contains("refuses its credential"), "{why}");
    assert!(!refusing.asked_for(TEST_MATCH));

    let cured = tool(&accepted());
    let ctx = ctx.with_http(cured.clone());
    crate::automations::tested(&ctx, true).await;

    let proof = super::super::proof(&ctx);
    let why = proof.why.unwrap_or_default();
    assert_eq!(proof.state, ProofState::Unproven);
    assert!(!why.contains("credential"), "{why}");
    assert!(why.contains("Sintel"), "{why}");
    assert!(
        why.contains("searches the indexers again by itself from "),
        "{why}"
    );
    assert!(cured.asked_for(CREDENTIALS));
    assert!(!cured.asked_for(TEST_MATCH));
}

#[tokio::test]
async fn a_search_that_came_to_nothing_known_is_waited_on_as_one_made() {
    let project = Scratch::new("cross-seed-unknown-search");
    let http = tool_but(TEST_MATCH, down());
    let ctx = machine(&project, http.clone());

    crate::automations::tested(&ctx, true).await;
    crate::automations::tested(&ctx, true).await;

    let asked = http
        .requests()
        .iter()
        .filter(|sent| sent.url.ends_with(TEST_MATCH))
        .count();
    assert_eq!(asked, 1);
}

#[tokio::test]
async fn a_test_that_had_no_indexer_searched_is_run_again_at_each_wake() {
    for (name, http, path) in [
        ("cross-seed-own-file-again", empty(down()), TEST_FILE),
        (
            "cross-seed-unsearched-again",
            tool_but(
                TEST_MATCH,
                answered(&json!({ "state": "unsearched", "why": "the client is down" })),
            ),
            TEST_MATCH,
        ),
    ] {
        let project = Scratch::new(name);
        let ctx = machine(&project, http.clone());

        crate::automations::tested(&ctx, true).await;
        crate::automations::tested(&ctx, true).await;

        let asked = http
            .requests()
            .iter()
            .filter(|sent| sent.url.ends_with(path))
            .count();
        assert_eq!(asked, 2, "{name}");
    }
}

#[tokio::test]
async fn a_test_the_operator_asked_for_that_searched_nothing_ends_no_wait() {
    let project = Scratch::new("cross-seed-still-waits");
    let unmatched = answered(&json!({ "state": "unmatched", "item": "Sintel" }));
    let http = tool_but(TEST_MATCH, unmatched);
    let ctx = machine(&project, http.clone());
    crate::automations::tested(&ctx, true).await;
    let refusing = ctx.clone().with_http(tool(&refused()));
    assert_eq!(proved(&refusing).await.proof.state, ProofState::Unproven);

    crate::automations::tested(&ctx, true).await;

    let searches = http.requests();
    let searches = searches
        .iter()
        .filter(|sent| sent.url.ends_with(TEST_MATCH));
    assert_eq!(searches.count(), 1);
}

#[test]
fn a_search_begun_by_a_clock_that_was_ahead_is_not_waited_on() {
    let ahead = super::super::Tries {
        missed: 1,
        last: 1_000_000,
        ..super::super::Tries::default()
    };
    assert!(ahead.waiting(1_000_000));
    assert!(!ahead.waiting(999_999));
}

/// Whether `ran` had an item searched for on a machine whose tool answers as `http` does.
async fn searched_by<F: std::future::Future>(name: &str, ran: impl FnOnce(Ctx) -> F) -> bool {
    let project = Scratch::new(name);
    let http = tool(&accepted());
    let ctx = machine(&project, http.clone());
    let _ = tokio::time::timeout(std::time::Duration::from_secs(20), ran(ctx)).await;
    http.asked_for(TEST_MATCH)
}

#[tokio::test]
async fn the_end_of_a_wiring_pass_and_the_hourly_wake_each_run_the_test() {
    let seeded = |ctx: Ctx| async move {
        let _ = Box::pin(crate::seed::run::seed(&ctx, false)).await;
    };
    assert!(searched_by("cross-seed-seeded", seeded).await);
    let woken = |ctx: Ctx| async move {
        let _ = Box::pin(crate::app::upkeep::upkeep(&ctx, crate::app::upkeep::WAKING)).await;
    };
    assert!(searched_by("cross-seed-woken", woken).await);
}
