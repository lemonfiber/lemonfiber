use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::http::StatusCode;

use super::{Counts, FRESH, MOST, PATH, Reading, SORT, WITHIN, page, passed_on, routed, written};
use crate::tests::{asked, kit};

/// A page of an upstream naming what nobody asked it for.
const UPSTREAM: &str = "# HELP songs How many songs.\n\
                        # TYPE songs gauge\n\
                        songs{model=\"song\"} 12\n\
                        # HELP songs_played Who played what.\n\
                        # TYPE songs_played counter\n\
                        songs_played{client=\"the phone\"} 3\n\
                        # a remark on songs\n\
                        \n\
                        scans 4\n\
                        # EOF\n";

/// A reading answering `page` each time, counting how often it was made.
fn counted(page: Option<String>) -> (Reading, Arc<AtomicUsize>) {
    let made = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&made);
    let reading: Reading = Arc::new(move || {
        counting.fetch_add(1, Ordering::SeqCst);
        let page = page.clone();
        Box::pin(async move { page })
    });
    (reading, made)
}

#[tokio::test]
async fn the_page_is_answered_to_a_get_without_a_key_beside_the_contracts() {
    let (reading, _) = counted(Some("songs 1\n".to_owned()));
    let kit = kit().answering(page(reading));
    assert_eq!(
        asked(kit.clone(), "GET", PATH, None).await,
        (StatusCode::OK, SORT.to_owned(), "songs 1\n".to_owned())
    );
    for (method, path, status) in [
        ("POST", PATH, StatusCode::METHOD_NOT_ALLOWED),
        ("GET", "/metrics/", StatusCode::NOT_FOUND),
        (
            "GET",
            "/lemonfiber/adapter/v1/about",
            StatusCode::UNAUTHORIZED,
        ),
    ] {
        assert_eq!(
            asked(kit.clone(), method, path, None).await.0,
            status,
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn an_upstream_that_could_not_be_read_has_no_page_rather_than_an_empty_one() {
    for unread in [None, Some(String::new()), Some("a".repeat(MOST + 1))] {
        let (reading, _) = counted(unread);
        assert_eq!(
            asked(kit().answering(page(reading)), "GET", PATH, None).await,
            (
                StatusCode::SERVICE_UNAVAILABLE,
                String::new(),
                String::new()
            )
        );
    }
}

#[tokio::test]
async fn a_reading_that_takes_too_long_is_given_up() {
    let reading: Reading = Arc::new(|| Box::pin(std::future::pending()));
    let page = routed(reading, FRESH, Duration::from_millis(5));
    assert_eq!(
        asked(kit().answering(page), "GET", PATH, None).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn one_reading_answers_every_scrape_while_it_is_fresh_and_none_after() {
    for (fresh, read) in [(FRESH, 1), (Duration::ZERO, 3)] {
        for page in [None, Some("songs 1\n".to_owned())] {
            let (reading, made) = counted(page);
            let kit = kit().answering(routed(reading, fresh, WITHIN));
            for _ in 0..3 {
                let _ = asked(kit.clone(), "GET", PATH, None).await;
            }
            assert_eq!(made.load(Ordering::SeqCst), read, "{fresh:?}");
        }
    }
}

#[test]
fn only_the_series_named_are_passed_on_with_what_is_said_of_them() {
    assert_eq!(
        passed_on(UPSTREAM, &["songs", "scans"]).as_deref(),
        Some(
            "# HELP songs How many songs.\n\
             # TYPE songs gauge\n\
             songs{model=\"song\"} 12\n\
             scans 4\n"
        )
    );
}

#[test]
fn a_page_holding_no_sample_of_a_named_series_is_none() {
    for (page, series) in [
        (UPSTREAM, "albums"),
        ("", "songs"),
        ("# TYPE songs gauge\n", "songs"),
        ("<html>songs</html>", "songs"),
    ] {
        assert_eq!(passed_on(page, &[series]), None, "{page}");
    }
}

#[test]
fn counts_are_written_as_gauges_and_one_with_no_sample_is_left_out() {
    let films = Counts {
        name: "lemonfiber_library_items",
        help: "How many items the library holds.",
        label: "kind",
        samples: vec![("film", 2), ("song", 0)],
    };
    let none = Counts {
        name: "lemonfiber_streams",
        help: "How many streams are playing.",
        label: "method",
        samples: Vec::new(),
    };
    assert_eq!(
        written(&[none.clone(), films]).as_deref(),
        Some(
            "# HELP lemonfiber_library_items How many items the library holds.\n\
             # TYPE lemonfiber_library_items gauge\n\
             lemonfiber_library_items{kind=\"film\"} 2\n\
             lemonfiber_library_items{kind=\"song\"} 0\n"
        )
    );
    assert_eq!(written(&[none]), None);
}
