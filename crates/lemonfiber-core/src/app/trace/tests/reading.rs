//! Tracing against the services: what is read, and what cannot be.

use lemonfiber_fixtures::shelved::Shelf;

use super::*;

/// A context whose media server the trace cannot ask — it has not moved into its plugin,
/// so the library stage is simply left unanswered, as on the curator-only slices.
fn ctx(items: Answer, history: Answer, queue: Answer) -> Ctx {
    ctx_with(&Fake::curator(items, history, queue))
}

/// A context that can reach its media server as well as its curators, each moved into its
/// plugin.
fn ctx_with_media_server(fake: &Fake) -> Ctx {
    let mut context = ctx_with(fake);
    context.seams.engine = Arc::new(
        curators::running(&curators::ALL).alongside(crate::test_support::media::running()),
    );
    crate::test_support::media::moved_in(&context);
    context
}

#[tokio::test]
async fn tracing_a_matched_item_reads_its_history_and_queue() {
    // Grabbed in history, and the queue shows it downloading — the trace reads both.
    let context = ctx(
        monitored(),
        happened(Outcome::Grabbed),
        answered(&queued(Stage::Downloading, false)),
    );
    let report = trace(&context, "expanse", None, false)
        .await
        .unwrap_or_default();
    assert!(report.matched);
    assert_eq!(report.furthest, Stage::Downloading);
}

#[tokio::test]
async fn a_matched_item_whose_reads_fail_reports_them_unavailable() {
    // The item is found, but its history and queue come back unreadable: the trace
    // reports both as unavailable rather than inferring the item stalled.
    let context = ctx(monitored(), refusing(), refusing());
    let report = trace(&context, "expanse", None, false)
        .await
        .unwrap_or_default();
    assert!(report.matched);
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.contains("history could not be read"))
    );
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.contains("queue could not be read"))
    );
}

#[tokio::test]
async fn tracing_a_term_no_item_matches_is_not_monitored() {
    let context = ctx(
        answered(&Vec::<FoundItem>::new()),
        nothing_happened(),
        nothing_queued(),
    );
    let report = trace(&context, "nothing here", None, false)
        .await
        .unwrap_or_default();
    assert!(!report.matched);
    assert_eq!(report.furthest, Stage::NotMonitored);
}

#[tokio::test]
async fn tracing_names_every_service_whose_library_cannot_be_read_and_never_says_nobody_asked() {
    let unreadable = ctx(refusing(), nothing_happened(), nothing_queued());
    let report = trace(&unreadable, "expanse", None, false)
        .await
        .unwrap_or_default();
    assert!(!report.matched);
    assert_eq!(report.furthest, Stage::NotMonitored);
    let mut untraced = report.untraced.clone();
    untraced.sort();
    assert_eq!(untraced, ["Lidarr", "Radarr", "Sonarr"]);
    assert_ne!(report.stall.as_deref(), Stage::NotMonitored.stall());
    for curator in &report.untraced {
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding
                    .starts_with(&format!("could not be traced through {curator}"))),
            "{report:?}"
        );
    }
}

#[tokio::test]
async fn a_term_the_readable_services_do_not_hold_beside_one_unreadable_is_not_said_unasked() {
    let fake = Fake::curator(
        answered(&Vec::<FoundItem>::new()),
        nothing_happened(),
        nothing_queued(),
    );
    let http = Transport::by_path(vec![
        (curating(curators::MUSIC, "find_items"), refusing()),
        (curated("find_items"), answered(&Vec::<FoundItem>::new())),
    ]);
    let context = curators::reaching(unmoved(&fake).with_http(http), &curators::ALL);

    let report = trace(&context, "the slip", None, false)
        .await
        .unwrap_or_default();

    assert!(!report.matched);
    assert_eq!(report.untraced, ["Lidarr"]);
    assert_ne!(report.stall.as_deref(), Stage::NotMonitored.stall());
    assert_eq!(report.findings.len(), 1, "{report:?}");
}

#[tokio::test]
async fn a_curator_whose_adapter_cannot_be_asked_is_named_and_nobody_is_not_said_to_have_asked() {
    let mut context = ctx(
        answered(&Vec::<FoundItem>::new()),
        nothing_happened(),
        nothing_queued(),
    );
    context.seams.engine = Arc::new(curators::running(&[curators::FILM, TELEVISION]));

    let report = trace(&context, "the slip", None, false)
        .await
        .unwrap_or_default();

    assert!(!report.matched);
    assert_eq!(report.untraced, ["Lidarr"]);
    assert_ne!(report.stall.as_deref(), Stage::NotMonitored.stall());
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.starts_with("could not be traced through Lidarr")),
        "{report:?}"
    );
}

#[tokio::test]
async fn an_item_matched_beyond_an_unreadable_service_still_names_that_service() {
    let fake = Fake::curator(monitored(), nothing_happened(), nothing_queued());
    let http = Transport::by_path(vec![
        (curating(curators::MUSIC, "find_items"), refusing()),
        (curated("find_items"), monitored()),
        (curated("item_history"), nothing_happened()),
        (curated("item_queue"), nothing_queued()),
        (curated("item_parts"), answered(&Vec::<ItemPart>::new())),
        (curated("wanting"), answered(&false)),
    ]);
    let context = curators::reaching(unmoved(&fake).with_http(http), &curators::ALL);

    let report = trace(&context, "expanse", None, false)
        .await
        .unwrap_or_default();

    assert!(report.matched, "{report:?}");
    assert_eq!(report.untraced, ["Lidarr"]);
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.starts_with("could not be traced through Lidarr"))
    );
}

#[tokio::test]
async fn a_term_no_service_holds_where_every_one_was_read_is_nobody_asking() {
    let report = trace(
        &ctx(
            answered(&Vec::<FoundItem>::new()),
            nothing_happened(),
            nothing_queued(),
        ),
        "nothing here",
        None,
        false,
    )
    .await
    .unwrap_or_default();
    assert!(report.untraced.is_empty());
    assert!(report.findings.is_empty());
    assert_eq!(report.stall.as_deref(), Stage::NotMonitored.stall());
}

#[tokio::test]
async fn an_item_a_curator_answered_by_an_integer_is_asked_after_by_that_integer() {
    let fake = Fake::curator(
        answered(&serde_json::json!([
            { "id": 1, "title": "The Expanse", "year": null, "monitored": true }
        ])),
        nothing_happened(),
        nothing_queued(),
    );
    let http = fake.transport();
    let context = curators::reaching(
        unmoved(&fake).with_http(Arc::<Transport>::clone(&http)),
        &curators::ALL,
    );

    let report = trace(&context, "expanse", None, false)
        .await
        .unwrap_or_default();

    assert!(report.matched, "{report:?}");
    let ids: Vec<serde_json::Value> = http
        .requests()
        .iter()
        .filter(|sent| {
            ["item_history", "item_queue", "item_parts"]
                .iter()
                .any(|operation| sent.url.contains(curated(operation)))
        })
        .filter_map(|sent| {
            let posted: serde_json::Value = serde_json::from_str(sent.body.as_deref()?).ok()?;
            posted.get("id").cloned()
        })
        .collect();
    assert_eq!(ids, vec![serde_json::json!(1); 3]);
}

#[tokio::test]
async fn tracing_a_matched_item_present_in_the_library_reports_available() {
    // Imported in history, and the media server confirms it is in the library: the
    // trace runs all the way to available, on the media server stage, marked uncertain.
    let context = ctx_with_media_server(&Fake {
        holds: answered(&true),
        ..Fake::curator(monitored(), happened(Outcome::Imported), nothing_queued())
    });
    let report = trace(&context, "expanse", None, false)
        .await
        .unwrap_or_default();
    assert_eq!(report.furthest, Stage::Available);
    assert_eq!(report.confidence, crate::trace::Confidence::Uncertain);
    assert!(
        report
            .stages
            .iter()
            .any(|stage| stage.stage == Stage::Available && stage.service == "Jellyfin")
    );
}

#[tokio::test]
async fn a_media_server_with_nothing_reads_as_absent() {
    // The library answers, holding nothing: a confirmed absence, not an unknown.
    let presence = library_presence(
        Some(&Shelf::holding(Some(false))),
        TitleKind::Tv,
        "The Expanse",
    )
    .await;
    assert_eq!(presence, Some(Presence::Absent));
}

#[tokio::test]
async fn a_media_server_that_will_not_answer_leaves_presence_unknown() {
    // The library cannot be read: presence is unknown — never inferred as absent.
    let presence = library_presence(
        Some(&Shelf::holding(None)),
        TitleKind::Movies,
        "The Expanse",
    )
    .await;
    assert_eq!(presence, None);
}

#[tokio::test]
async fn tracing_over_an_unreadable_stack_is_an_error() {
    let bad = a_context().over(nowhere()).build();
    assert!(trace(&bad, "anything", None, false).await.is_err());
}

/// The curators' reads with the television curator answering what is stuck as `stuck`.
fn stuck_as(stuck: Answer) -> Fake {
    Fake {
        stuck,
        ..Fake::curator(monitored(), nothing_happened(), nothing_queued())
    }
}

/// The television curator holds a stuck series and the others nothing, so the one stuck
/// item is listed, tagged with the service holding it, and the list is complete.
#[tokio::test]
async fn stuck_lists_each_stuck_item_tagged_with_its_service() {
    let report = super::super::stuck(&ctx_with(&stuck_as(answered(&[StuckItem {
        title: "The Expanse".to_owned(),
        stage: Stage::Downloading,
        queued: None,
        title_id: None,
        release: None,
    }]))))
    .await
    .unwrap_or_default();
    assert!(
        report
            .items
            .iter()
            .any(|entry| entry.title == "The Expanse" && entry.service == "Sonarr")
    );
    assert!(!report.incomplete);
}

/// A curator that will not say what is stuck is reported as leaving the list possibly
/// short, rather than read as nothing stuck.
#[tokio::test]
async fn stuck_marks_the_list_incomplete_where_a_queue_cannot_be_read() {
    let report = super::super::stuck(&ctx_with(&stuck_as(refusing())))
        .await
        .unwrap_or_default();
    assert!(report.items.is_empty());
    assert!(report.incomplete);
}

/// No curator's adapter runs, so none can be asked: nothing was asked, so the list is
/// empty and complete rather than incomplete.
#[tokio::test]
async fn stuck_over_curators_that_have_not_started_finds_nothing() {
    let context = unmoved(&stuck_as(refusing()));
    let report = super::super::stuck(&context).await.unwrap_or_default();
    assert!(report.items.is_empty());
    assert!(!report.incomplete);
}

#[tokio::test]
async fn a_stuck_query_over_an_unreadable_stack_is_an_error() {
    let bad = a_context().over(nowhere()).build();
    assert!(super::super::stuck(&bad).await.is_err());
}
