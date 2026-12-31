//! What a permit withholds of a call, changes in it, and is told of it.

use std::sync::Arc;

use lemonfiber_fixtures::http::Answer;

use super::super::{Judged, Permit};
use super::{adapter, asked, Failure};

/// Withholds every call but one posting the month it holds, which it posts a year on and
/// answers doubled, or not at all where the answer is odd.
struct Judging(&'static str);

impl Permit for Judging {
    fn asking(&self, call: Judged<'_>) -> Result<Option<String>, String> {
        if call.asked == self.0 {
            return Ok(Some("\"2027-10\"".to_owned()));
        }
        Err(format!("{} {}", call.capability, call.operation))
    }

    fn answering(&self, call: Judged<'_>, answer: &str) -> Result<Option<String>, String> {
        let answered: u32 = answer.parse().unwrap_or_default();
        if answered % 2 == 1 {
            return Err(format!("{} answered {answered}", call.operation));
        }
        Ok(Some((answered * 2).to_string()))
    }
}

#[tokio::test]
async fn a_call_its_permit_withholds_is_never_sent_and_is_no_answer_outside_the_contract() {
    let (fake, client, told) = adapter(Answer::reply(200, "7"));
    let client = client.permitted_by(Arc::new(Judging("another month")));

    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::LeftToOperator { service, detail })
            if service == "plex-adapter" && detail == "download.torrent moved"
    ));
    assert!(fake.requests().is_empty());
    assert_eq!(told.count(), 0);
}

#[tokio::test]
async fn a_permitted_call_posts_and_is_answered_what_its_permit_says() {
    let (fake, client, _) = adapter(Answer::reply(200, "8"));
    let client = client.permitted_by(Arc::new(Judging("\"2026-10\"")));

    assert_eq!(asked::<u32>(&client).await.ok(), Some(16));
    let posted: Vec<Option<String>> = fake
        .requests()
        .into_iter()
        .map(|request| request.body)
        .collect();
    assert_eq!(posted, [Some("\"2027-10\"".to_owned())]);
}

#[tokio::test]
async fn an_answer_its_permit_refuses_is_refused_and_told_to_nobody() {
    let (_, client, told) = adapter(Answer::reply(200, "7"));
    let client = client.permitted_by(Arc::new(Judging("\"2026-10\"")));

    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Refused { detail, .. }) if detail == "moved answered 7"
    ));
    assert_eq!(told.count(), 0);
}

/// Lets every call through, and counts those nothing came of.
#[derive(Default)]
struct Counting(std::sync::atomic::AtomicUsize);

impl Permit for Counting {
    fn asking(&self, _call: Judged<'_>) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn answering(&self, _call: Judged<'_>, _answer: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn untaken(&self, _call: Judged<'_>) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

#[tokio::test]
async fn a_permit_is_told_only_where_it_is_certain_that_nothing_came_of_a_call() {
    let refusal = |kind: &str, status| {
        Answer::served(
            status,
            "application/problem+json",
            format!(r#"{{"kind":"{kind}","detail":"no"}}"#),
        )
    };
    for (answer, told) in [
        (Answer::unreached("refused"), 1),
        (Answer::went_quiet("no answer"), 0),
        (refusal("unavailable", 503), 0),
        (Answer::reply(200, "7"), 0),
    ] {
        let counting = Arc::new(Counting::default());
        let (_, client, _) = adapter(answer.clone());
        let client = client.permitted_by(Arc::clone(&counting) as Arc<dyn Permit>);

        let _ = asked::<u32>(&client).await;

        let counted = counting.0.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(counted, told, "{answer:?}");
    }
}
