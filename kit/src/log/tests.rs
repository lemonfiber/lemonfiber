use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::Instant;

use super::since;
use crate::testing::{server, SIGNED_IN};

/// The newest second of the logs here.
const NOW: u64 = 1_800_000_000;

/// A page of entries, each its id and how many seconds before [`NOW`] it was written, or
/// none where it names no moment.
fn page(entries: &[(u64, Option<u64>)]) -> Answer {
    let items: Vec<serde_json::Value> = entries
        .iter()
        .map(|(id, before)| {
            let date = before
                .and_then(|before| Instant::from_seconds(NOW - before).calendar())
                .map(|text| format!("{text}.1234567Z"))
                .unwrap_or_default();
            serde_json::json!({ "Id": id, "Type": "UserCreated", "UserId": "a", "Date": date })
        })
        .collect();
    Answer::reply(200, serde_json::json!({ "Items": items }).to_string())
}

/// `count` entries falling from id `from`, each a second older than the one before it.
fn falling(from: u64, count: u64) -> Vec<(u64, Option<u64>)> {
    (0..count)
        .map(|nth| (from - nth, Some(1_000 - (from - nth))))
        .collect()
}

fn log(pages: Vec<Answer>) -> std::sync::Arc<Fake> {
    let mut answers = vec![Answer::reply(200, SIGNED_IN)];
    answers.extend(pages);
    Fake::in_turn(answers)
}

async fn read(fake: &std::sync::Arc<Fake>, ago: u64) -> Option<(bool, Vec<u64>)> {
    since(&server(fake), Instant::from_seconds(NOW - ago))
        .await
        .ok()
        .map(|read| {
            (
                read.reaches_back,
                read.entries.iter().map(super::Activity::id).collect(),
            )
        })
}

#[tokio::test]
async fn a_log_is_read_page_by_page_until_an_entry_from_before_the_moment() {
    let fake = log(vec![
        page(&falling(1_000, 100)),
        page(&falling(900, 100)),
        page(&falling(800, 100)),
    ]);

    let (reaches_back, met) = read(&fake, 250).await.unwrap_or_default();

    assert!(reaches_back);
    assert_eq!(met, (750..=1_000).rev().collect::<Vec<u64>>());
    let asked: Vec<String> = fake
        .requests()
        .into_iter()
        .skip(1)
        .map(|request| request.url)
        .collect();
    assert_eq!(asked.len(), 3);
    assert!(
        asked
            .iter()
            .any(|url| url.ends_with("StartIndex=200&Limit=100")),
        "{asked:?}"
    );
}

#[tokio::test]
async fn a_log_holding_nothing_from_before_the_moment_does_not_reach_back() {
    let fake = log(vec![page(&falling(1_000, 30)), page(&[])]);
    let (reaches_back, met) = read(&fake, 500).await.unwrap_or_default();
    assert!(!reaches_back);
    assert_eq!(met.len(), 30);

    let empty = log(vec![page(&[])]);
    assert_eq!(read(&empty, 500).await, Some((false, Vec::new())));
}

#[tokio::test]
async fn an_entry_moved_onto_the_next_page_by_a_newer_one_is_met_once() {
    let fake = log(vec![
        page(&[(9, Some(1)), (8, Some(2))]),
        page(&[(8, Some(2)), (7, Some(3))]),
        page(&[(2, Some(600))]),
    ]);
    assert_eq!(read(&fake, 500).await, Some((true, vec![9, 8, 7])));
}

#[tokio::test]
async fn an_entry_naming_no_moment_is_kept_and_ends_nothing() {
    let fake = log(vec![
        page(&[(9, Some(1)), (8, None), (7, Some(3))]),
        page(&[]),
    ]);
    assert_eq!(read(&fake, 500).await, Some((false, vec![9, 8, 7])));
}

#[tokio::test]
async fn a_log_of_which_a_later_page_cannot_be_read_is_a_failure() {
    let fake = log(vec![
        page(&falling(1_000, 100)),
        Answer::reply(200, "not json"),
    ]);
    assert_eq!(read(&fake, 900).await, None);
    let refused = log(vec![page(&falling(1_000, 100)), Answer::reply(500, "")]);
    assert_eq!(read(&refused, 900).await, None);
}

#[tokio::test]
async fn a_server_that_gives_the_same_page_again_is_a_failure() {
    let same = || page(&[(9, Some(1)), (8, Some(2))]);
    let fake = log(vec![same(), same()]);
    assert_eq!(read(&fake, 500).await, None);
}
