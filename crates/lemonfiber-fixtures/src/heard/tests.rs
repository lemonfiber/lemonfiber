use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lemonfiber_ports::docker::{LogLine, Stream};
use lemonfiber_ports::narration::Narrator;

use super::Heard;

#[tokio::test]
async fn every_line_is_kept_in_the_order_it_was_said() {
    let heard = Heard::default();

    heard.say("first").await;
    heard.say("second").await;

    assert_eq!(heard.said(), vec!["first".to_owned(), "second".to_owned()]);
}

#[tokio::test]
async fn every_line_of_a_pull_is_kept_apart_from_what_was_said() {
    let heard = Heard::default();

    heard.pulled("library Pulling").await;
    heard.say("waiting").await;

    assert_eq!(heard.pull_lines(), vec!["library Pulling".to_owned()]);
    assert_eq!(heard.said(), vec!["waiting".to_owned()]);
}

#[tokio::test]
async fn every_log_line_is_kept_apart_from_what_was_said() {
    let heard = Heard::default();

    heard
        .logged(&LogLine {
            service: "jellyfin".to_owned(),
            stream: Stream::Stdout,
            stamped: None,
            line: "started".to_owned(),
        })
        .await;
    heard.say("waiting").await;

    assert_eq!(heard.log_lines(), vec!["started".to_owned()]);
    assert_eq!(heard.said(), vec!["waiting".to_owned()]);
}

/// What is done as a log is opened is done then, once, and not as its lines are handed on.
#[tokio::test]
async fn what_is_done_as_a_log_is_opened_is_done_before_its_lines() {
    let opened = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&opened);
    let heard = Heard::opening(move || {
        counted.fetch_add(1, Ordering::Relaxed);
    });

    heard.logs_opened().await;
    let before = opened.load(Ordering::Relaxed);
    heard
        .logged(&LogLine {
            service: "jellyfin".to_owned(),
            stream: Stream::Stdout,
            stamped: None,
            line: "started".to_owned(),
        })
        .await;
    Heard::default().logs_opened().await;

    assert_eq!((before, opened.load(Ordering::Relaxed)), (1, 1));
}
