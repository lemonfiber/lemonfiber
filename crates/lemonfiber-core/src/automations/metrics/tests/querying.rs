//! The store read with `PromQL` by the renderer: only with the key minted for it, every
//! target's days within the query's reach, and refused as Prometheus refuses.

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_manifest::Date;
use lemonfiber_metrics::labels::Labels;
use lemonfiber_metrics::query::Source;

use super::super::querying::{answered, Answer, Asked, Asking, Fault, Parameters, Unanswered};
use super::super::reading::Kept;
use super::super::renderer::Keyed;
use super::super::store::Open;
use crate::app::Ctx;
use crate::error::codes::automation::QUERY_REFUSED;
use crate::ports::digest::sha256;

/// The key the renderer was minted in these cases.
const KEY: &str = "a-key-minted-for-the-renderer";

/// The first day the store holds, and its first millisecond.
const FIRST: &str = "2026-12-15";
const FIRST_MS: i64 = 1_797_292_800_000;

fn on(day: &str) -> Date {
    Date::parse(day).unwrap_or_else(|| unreachable!())
}

fn up(target: &str) -> Labels {
    Labels::from([
        ("__name__".to_owned(), "up".to_owned()),
        ("job".to_owned(), target.to_owned()),
    ])
}

/// A machine whose store holds `up` for two targets over two days, and whose renderer was
/// minted [`KEY`] where `minted`.
fn machine(name: &str, minted: bool) -> (Scratch, Ctx) {
    let project = Scratch::new(name);
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.env_file = Some(project.join(".env"));
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    let store = project.join("data").join("metrics");
    let mut open = Open::default();
    for (target, day, at_ms, value) in [
        ("one", FIRST, FIRST_MS, 1.0),
        ("one", "2026-12-16", FIRST_MS + 86_400_000, 0.0),
        ("two", FIRST, FIRST_MS + 30_000, 1.0),
    ] {
        let _ = open.append(&store, target, on(day), at_ms, &[(up(target), value, None)]);
    }
    if minted {
        let _ = crate::settings::kept::changed(
            &project.join("metrics-renderer.json"),
            &mut |kept: &mut Keyed| {
                kept.key = Some(sha256(KEY));
                Ok(())
            },
        );
    }
    (project, ctx)
}

fn asked(key: &str, asking: Asking, parameters: &[(&str, &str)]) -> Asked {
    let given = |name: &str| {
        parameters
            .iter()
            .find(|(asked, _)| *asked == name)
            .map(|(_, value)| (*value).to_owned())
    };
    Asked {
        presented: key.to_owned(),
        from: None,
        asking,
        parameters: Parameters {
            query: given("query"),
            time: given("time"),
            start: given("start"),
            end: given("end"),
            step: given("step"),
        },
    }
}

fn seconds(at_ms: i64) -> String {
    (at_ms / 1000).to_string()
}

#[tokio::test]
async fn the_renderers_key_reads_every_targets_days() {
    let (_project, ctx) = machine("metrics-query-read", true);
    let instant = asked(
        KEY,
        Asking::Instant,
        &[("query", "sum(up)"), ("time", &seconds(FIRST_MS + 60_000))],
    );
    let Ok(Answer::Vector(summed)) = answered(&ctx, instant).await else {
        unreachable!("the renderer's key reads the store")
    };
    assert_eq!(summed.first().map(|sample| sample.value), Some(2.0));

    let start = seconds(FIRST_MS + 60_000);
    let end = seconds(FIRST_MS + 60_000 + 86_400_000);
    let range = asked(
        KEY,
        Asking::Range,
        &[
            ("query", "up"),
            ("start", &start),
            ("end", &end),
            ("step", "1d"),
        ],
    );
    let Ok(Answer::Matrix(series)) = answered(&ctx, range).await else {
        unreachable!("the renderer's key reads a range")
    };
    let read: Vec<(Option<&String>, Vec<f64>)> = series
        .iter()
        .map(|each| {
            (
                each.labels.get("job"),
                each.points.iter().map(|point| point.value).collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some(&"one".to_owned()), vec![1.0, 0.0]),
            (Some(&"two".to_owned()), vec![1.0]),
        ]
    );
}

#[tokio::test]
async fn a_query_without_the_renderers_key_reads_nothing() {
    let (_project, ctx) = machine("metrics-query-unkeyed", true);
    let (_bare, unminted) = machine("metrics-query-unminted", false);
    let query = [("query", "up")];

    for (ctx, key) in [(&ctx, "guessed"), (&ctx, ""), (&unminted, KEY)] {
        let refused = answered(ctx, asked(key, Asking::Instant, &query)).await;
        let Err(Unanswered::Key(problem)) = refused else {
            unreachable!("a key that is not the renderer's is refused")
        };
        assert_eq!(problem.code, QUERY_REFUSED);
    }
}

#[tokio::test]
async fn a_query_prometheus_would_refuse_is_refused_as_it_would() {
    let (_project, ctx) = machine("metrics-query-refused", true);
    let unread = answered(&ctx, asked(KEY, Asking::Instant, &[("query", "up +")])).await;
    let ranged = answered(
        &ctx,
        asked(KEY, Asking::Range, &[("query", "up"), ("start", "x")]),
    )
    .await;
    let faults: Vec<Option<Fault>> = [unread, ranged]
        .into_iter()
        .map(|refused| match refused {
            Err(Unanswered::Query(refused)) => Some(refused.fault),
            _ => None,
        })
        .collect();
    assert_eq!(faults, [Some(Fault::BadData), Some(Fault::BadData)]);
}

#[test]
fn what_was_asked_is_shown_without_its_key() {
    let shown = format!("{:?}", asked(KEY, Asking::Range, &[("query", "up")]));
    assert!(!shown.contains(KEY), "{shown}");
    assert!(shown.contains("withheld"), "{shown}");
}

#[test]
fn the_store_answers_what_is_wanted_within_reach_and_no_more_than_it_may_hold() {
    let (project, _ctx) = machine("metrics-query-kept", false);
    let kept = Kept {
        store: Some(project.join("data").join("metrics")),
    };
    let everything = |_: &Labels| true;
    let only_two = |labels: &Labels| labels.get("job").is_some_and(|job| job == "two");
    let counted = |from_ms, to_ms, wanted: &dyn Fn(&Labels) -> bool, most| {
        kept.select(from_ms, to_ms, wanted, most)
            .map(|series| series.iter().map(|each| each.points.len()).sum::<usize>())
    };

    assert_eq!(counted(i64::MIN, i64::MAX, &everything, 10), Some(3));
    assert_eq!(
        counted(FIRST_MS, FIRST_MS + 30_000, &everything, 10),
        Some(2)
    );
    assert_eq!(
        counted(FIRST_MS + 1, FIRST_MS + 29_999, &everything, 10),
        Some(0)
    );
    assert_eq!(counted(i64::MIN, i64::MAX, &only_two, 10), Some(1));
    assert_eq!(counted(i64::MIN, i64::MAX, &everything, 2), None);
    assert_eq!(
        counted(FIRST_MS + 86_400_000, i64::MAX, &everything, 10),
        Some(1)
    );
    let nowhere = Kept { store: None };
    assert_eq!(
        nowhere.select(i64::MIN, i64::MAX, &everything, 10),
        Some(Vec::new())
    );
}
