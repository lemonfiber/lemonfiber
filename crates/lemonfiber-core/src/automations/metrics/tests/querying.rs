//! The store read with `PromQL` by the renderer: only with the key minted for it, every
//! target's days within the query's reach, and refused as Prometheus refuses.

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_manifest::Date;
use lemonfiber_metrics::labels::Labels;
use lemonfiber_metrics::query::Source;

use super::super::querying::{answered, Asked, Asking, Parameters, Queried};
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
                kept.of = Some("grafana".to_owned());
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
            limit: given("limit"),
            matches: parameters
                .iter()
                .filter(|(asked, _)| *asked == "match[]")
                .map(|(_, value)| (*value).to_owned())
                .collect(),
            label: given("label").unwrap_or_default().into_bytes(),
        },
    }
}

fn seconds(at_ms: i64) -> String {
    (at_ms / 1000).to_string()
}

/// The status and the JSON a query was answered with, where the key was taken.
fn said(queried: Result<Queried, Box<crate::error::Problem>>) -> Option<(u16, String)> {
    queried.ok().map(|queried| {
        (
            queried.status,
            String::from_utf8_lossy(&queried.octets.bytes).into_owned(),
        )
    })
}

#[tokio::test]
async fn the_renderers_key_reads_every_targets_days() {
    let (_project, ctx) = machine("metrics-query-read", true);
    let instant = asked(
        KEY,
        Asking::Instant,
        &[("query", "sum(up)"), ("time", &seconds(FIRST_MS + 60_000))],
    );
    let summed = said(answered(&ctx, instant).await);
    assert_eq!(
        summed,
        Some((
            200,
            format!(
                r#"{{"status":"success","data":{{"resultType":"vector","result":[{{"metric":{{}},"value":[{},"2"]}}]}}}}"#,
                seconds(FIRST_MS + 60_000)
            )
        ))
    );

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
    let next = seconds(FIRST_MS + 60_000 + 86_400_000);
    assert_eq!(
        said(answered(&ctx, range).await),
        Some((
            200,
            format!(
                r#"{{"status":"success","data":{{"resultType":"matrix","result":[{{"metric":{{"__name__":"up","job":"one"}},"values":[[{start},"1"],[{next},"0"]]}},{{"metric":{{"__name__":"up","job":"two"}},"values":[[{start},"1"]]}}]}}}}"#
            )
        ))
    );
}

#[tokio::test]
async fn a_query_without_the_renderers_key_reads_nothing() {
    let (_project, ctx) = machine("metrics-query-unkeyed", true);
    let (_bare, unminted) = machine("metrics-query-unminted", false);
    let query = [("query", "up")];

    for (ctx, key) in [(&ctx, "guessed"), (&ctx, ""), (&unminted, KEY)] {
        let refused = answered(ctx, asked(key, Asking::Instant, &query)).await;
        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(QUERY_REFUSED)
        );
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
    let refusals: Vec<Option<(u16, bool)>> = [unread, ranged]
        .into_iter()
        .map(|refused| {
            said(refused).map(|(status, body)| {
                (
                    status,
                    body.starts_with(r#"{"status":"error","errorType":"bad_data""#),
                )
            })
        })
        .collect();
    assert_eq!(refusals, [Some((400, true)), Some((400, true))]);
}

#[tokio::test]
async fn the_renderers_key_reads_the_labels_and_series_held() {
    let (_project, ctx) = machine("metrics-query-listed", true);
    let read = |asking, parameters: &'static [(&'static str, &'static str)]| {
        answered(&ctx, asked(KEY, asking, parameters))
    };
    let ok = |data: &str| Some((200, format!(r#"{{"status":"success","data":{data}}}"#)));

    assert_eq!(
        said(read(Asking::Labels, &[]).await),
        ok(r#"["__name__","job"]"#)
    );
    assert_eq!(
        said(
            read(
                Asking::LabelValues,
                &[("label", "job"), ("match[]", "up{job!=\"one\"}")]
            )
            .await
        ),
        ok(r#"["two"]"#)
    );
    assert_eq!(
        said(read(Asking::Series, &[("match[]", "up"), ("limit", "1")]).await),
        Some((
            200,
            r#"{"status":"success","data":[{"__name__":"up","job":"one"}],"warnings":["results truncated due to limit"]}"#
                .to_owned()
        ))
    );
    assert_eq!(
        said(read(Asking::Series, &[]).await),
        Some((
            400,
            r#"{"status":"error","errorType":"bad_data","error":"no match[] parameter provided"}"#
                .to_owned()
        ))
    );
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
    assert!(nowhere.labelled(i64::MIN, i64::MAX, &everything).is_empty());
}

#[test]
fn the_store_names_each_series_with_a_point_within_reach_once() {
    let (project, _ctx) = machine("metrics-query-labelled", false);
    let kept = Kept {
        store: Some(project.join("data").join("metrics")),
    };
    let everything = |_: &Labels| true;
    let only_two = |labels: &Labels| labels.get("job").is_some_and(|job| job == "two");
    let named = |from_ms, to_ms, wanted: &dyn Fn(&Labels) -> bool| {
        kept.labelled(from_ms, to_ms, wanted)
            .into_iter()
            .collect::<Vec<_>>()
    };

    assert_eq!(
        named(i64::MIN, i64::MAX, &everything),
        [up("one"), up("two")]
    );
    assert_eq!(
        named(FIRST_MS + 86_400_000, i64::MAX, &everything),
        [up("one")]
    );
    assert_eq!(
        named(FIRST_MS + 1, FIRST_MS + 29_999, &everything),
        Vec::<Labels>::new()
    );
    assert_eq!(named(i64::MIN, i64::MAX, &only_two), [up("two")]);
}

/// While the settings cannot be read, a query with the renderer's key reads nothing, and a key
/// taken out of its file is the renderer's no more.
#[tokio::test]
async fn nothing_is_read_and_a_key_taken_away_is_refused_while_the_settings_cannot_be_read() {
    let (project, ctx) = machine("metrics-query-unread", true);
    let dir: &std::path::Path = &project;
    let ctx = ctx.surrounded_by(crate::config::Surroundings {
        paths: Some(crate::config::paths::Paths::at(dir, dir)),
        ..crate::config::Surroundings::default()
    });
    assert!(std::fs::create_dir_all(project.join(".env")).is_ok());
    let query = asked(KEY, Asking::Labels, &[]);
    let command = crate::app::Command::Surface(crate::app::Surfacing::Query(Box::new(query)));

    let refused = crate::app::dispatch(command, &ctx).await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.code == crate::error::codes::config::CONFIG_UNREADABLE),
        "{refused:?}"
    );
    assert!(super::super::querying::holds(&ctx, KEY));
    assert!(std::fs::remove_file(project.join("metrics-renderer.json")).is_ok());
    assert!(!super::super::querying::holds(&ctx, KEY));
}
