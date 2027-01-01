//! The store read as the engine asks for it: every target's days within reach, each series
//! once and in order, and no more of them than a query may read.

use std::future::ready;
use std::sync::{Arc, Mutex};

use lunarlight_promql::{
    Engine, Labels, Limits, Metadata, Query, Samples, SamplesError, Selection, Series,
};

use super::super::reading::{apart, engine};
use super::super::store::Open;
use super::super::ticking::Ticking;
use super::querying::{FIRST, FIRST_MS, machine, on, up};
use crate::app::Ctx;

/// A day, in milliseconds.
const DAY_MS: i64 = 86_400_000;

/// A store that keeps what it was asked for and holds nothing.
#[derive(Default)]
struct Overheard(Mutex<Vec<Selection>>);

impl Samples for Overheard {
    fn select(
        &self,
        selection: Selection,
    ) -> impl Future<Output = Result<Vec<Series>, SamplesError>> + Send {
        if let Ok(mut asked) = self.0.lock() {
            asked.push(selection);
        }
        ready(Ok(Vec::new()))
    }

    fn series(
        &self,
        _: Selection,
    ) -> impl Future<Output = Result<Vec<Labels>, SamplesError>> + Send {
        ready(Ok(Vec::new()))
    }

    fn metadata(
        &self,
        _: Option<String>,
        _: usize,
    ) -> impl Future<Output = Result<Vec<Metadata>, SamplesError>> + Send {
        ready(Ok(Vec::new()))
    }
}

/// What the engine asks a store for to answer `query` at `at_ms` within `limits`.
async fn selection(ctx: &Ctx, query: &str, at_ms: i64, limits: Limits) -> Selection {
    let clock = Ticking(Arc::clone(&ctx.seams.clock));
    let engine = Engine::new(Overheard::default(), clock).limits(limits);
    let Ok(query) = Query::parse(query, limits) else {
        unreachable!("{query}")
    };
    let _ = engine.instant(&query, at_ms).await;
    let asked = engine
        .samples()
        .0
        .lock()
        .ok()
        .and_then(|mut asked| asked.pop());
    asked.unwrap_or_else(|| unreachable!())
}

/// How many samples `ctx`'s store answers `query` at `at_ms` with, within `limits`.
async fn counted(
    ctx: &Ctx,
    query: &str,
    at_ms: i64,
    limits: Limits,
) -> Result<usize, SamplesError> {
    let asked = selection(ctx, query, at_ms, limits).await;
    let series = engine(ctx).samples().select(asked).await?;
    Ok(series.iter().map(|one| one.samples.len()).sum())
}

/// The series `ctx`'s store names for `query` at `at_ms`, within `limits`.
async fn named(
    ctx: &Ctx,
    query: &str,
    at_ms: i64,
    limits: Limits,
) -> Result<Vec<Labels>, SamplesError> {
    let asked = selection(ctx, query, at_ms, limits).await;
    engine(ctx).samples().series(asked).await
}

#[tokio::test]
async fn the_store_answers_what_is_wanted_within_reach_and_no_more_than_it_may_hold() {
    let (_project, ctx) = machine("metrics-query-kept", false);
    let every = Limits::new();
    let next_day = FIRST_MS + DAY_MS;

    for (query, at_ms, limits, answer) in [
        ("up[2d]", next_day, every, Ok(3)),
        ("up[31s]", FIRST_MS + 30_000, every, Ok(2)),
        ("up[29s]", FIRST_MS + 29_999, every, Ok(0)),
        ("up{job=\"two\"}[2d]", next_day, every, Ok(1)),
        ("up[1h]", next_day, every, Ok(1)),
        ("up[2d]", next_day, every.samples(3).series(2), Ok(3)),
        (
            "up[2d]",
            next_day,
            every.samples(2),
            Err(SamplesError::TooManySamples),
        ),
        (
            "up[2d]",
            next_day,
            every.series(1),
            Err(SamplesError::TooManySeries),
        ),
        (
            "up{job=~\"t.*\"}[2d]",
            next_day,
            every.work(1),
            Err(SamplesError::TooMuchWork),
        ),
    ] {
        assert_eq!(
            counted(&ctx, query, at_ms, limits).await,
            answer,
            "{query} at {at_ms}"
        );
    }
}

#[tokio::test]
async fn the_store_names_each_series_with_a_point_within_reach_once() {
    let (_project, ctx) = machine("metrics-query-labelled", false);
    let every = Limits::new();
    let next_day = FIRST_MS + DAY_MS;

    for (query, at_ms, limits, answer) in [
        ("up[2d]", next_day, every, Ok(vec![up("one"), up("two")])),
        ("up[1h]", next_day, every, Ok(vec![up("one")])),
        ("up[29s]", FIRST_MS + 29_999, every, Ok(Vec::new())),
        ("up{job=\"two\"}[2d]", next_day, every, Ok(vec![up("two")])),
        (
            "up[2d]",
            next_day,
            every.series(1),
            Err(SamplesError::TooManySeries),
        ),
        (
            "up{job=~\"t.*\"}[2d]",
            next_day,
            every.work(1),
            Err(SamplesError::TooMuchWork),
        ),
    ] {
        assert_eq!(
            named(&ctx, query, at_ms, limits).await,
            answer,
            "{query} at {at_ms}"
        );
    }
}

/// An exporter's own times carry a sample into the day beside the one it was scraped on.
#[tokio::test]
async fn a_series_of_two_days_is_read_in_order_and_a_moment_both_hold_as_the_first_held_it() {
    let (project, ctx) = machine("metrics-query-midnight", false);
    let store = project.join("data").join("metrics");
    let midnight = FIRST_MS + DAY_MS;
    let mut open = Open::default();
    for (day, at_ms, value, own) in [
        (FIRST, midnight - 2_000, 1.0, None),
        (FIRST, midnight - 1_000, 2.0, Some(midnight + 100)),
        ("2026-12-16", midnight, 7.0, Some(midnight - 2_000)),
        ("2026-12-16", midnight + 30_000, 8.0, Some(midnight - 1_500)),
    ] {
        let scraped = [(up("three"), value, own)];
        assert!(
            open.append(&store, "three", on(day), at_ms, &scraped)
                .is_ok()
        );
    }

    let query = "up{job=\"three\"}[2d]";
    let asked = selection(&ctx, query, midnight + 30_000, Limits::new()).await;
    let read = engine(&ctx).samples().select(asked).await;
    let held: Vec<(i64, u64)> = read
        .iter()
        .flatten()
        .flat_map(|series| &series.samples)
        .map(|sample| (sample.at, sample.value.to_bits()))
        .collect();

    assert_eq!(
        held,
        [
            (midnight - 2_000, 1.0_f64.to_bits()),
            (midnight - 1_500, 8.0_f64.to_bits()),
            (midnight + 100, 2.0_f64.to_bits()),
        ]
    );
}

#[tokio::test]
async fn nothing_is_read_where_there_is_no_store_and_nothing_is_known_of_a_metric() {
    let (_project, mut ctx) = machine("metrics-query-nowhere", false);
    assert_eq!(
        engine(&ctx).samples().metadata(None, 1).await,
        Ok(Vec::new())
    );
    ctx.settings.stack_dir = None;
    let every = Limits::new();
    let at_ms = FIRST_MS + DAY_MS;

    assert_eq!(counted(&ctx, "up[2d]", at_ms, every).await, Ok(0));
    assert_eq!(named(&ctx, "up[2d]", at_ms, every).await, Ok(Vec::new()));
}

/// A query is worked out off the thread it was asked on, so the thread goes on with others.
#[tokio::test]
async fn a_query_is_worked_out_apart_from_the_thread_it_is_asked_on() {
    let asked_on = std::thread::current().id();
    let worked_on = apart(async { std::thread::current().id() }).await;
    assert_ne!(worked_on, asked_on);
}

/// A query that fell over is no answer, so whoever waits for it falls over with it.
#[tokio::test]
async fn a_query_that_falls_over_is_no_answer() {
    let waiting = tokio::spawn(apart(async { unreachable!("a query that falls over") }));
    let ended: Result<(), _> = waiting.await;
    assert!(ended.is_err_and(|stopped| stopped.is_panic()));
}
