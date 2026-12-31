//! What an invitation says it took back on its way, read back from the media server.

use std::sync::Arc;

use super::{a_server, invitation, inviting, our_offers, running, Answers};
use lemonfiber_core::app::Allowance;
use lemonfiber_core::ports::http::Http as _;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_testing::media;

/// What an invitation says it took back is read back: one lost once is taken back at a second
/// try, and one that is still there is named with that it can still be opened.
#[tokio::test]
async fn what_was_taken_back_is_said_once_it_was_read_back() {
    for (scratch, times, gone, off, left) in [
        ("back-second", 1, vec!["bo"], vec!["cy"], vec![]),
        ("back-never", 9, vec![], vec![], vec!["bo", "cy"]),
    ] {
        let server = media::losing(
            media::losing(a_server(Answers::accepted()), "withdraw", times),
            "suspend",
            times,
        );
        let ran = running(
            scratch,
            inviting("dee", Allowance::default()),
            server,
            our_offers,
        )
        .await;

        let made = invitation(&ran).unwrap_or_else(|| unreachable!("the offer answers"));
        assert_eq!(made.withdrawn, gone, "{scratch}");
        assert_eq!(made.suspended, off, "{scratch}");
        let still: Vec<&str> = made
            .not_taken_back
            .iter()
            .map(|one| one.name.as_str())
            .collect();
        assert_eq!(still, left, "{scratch}");
        assert!(made
            .not_taken_back
            .iter()
            .all(|one| one.known && one.said().contains("can still be opened")));
        assert_eq!(ran.deleted(), ["7", "7"], "{scratch}");
        assert_eq!(ran.suspended(), ["5", "5"], "{scratch}");
    }
}

/// Where the household cannot be read afterwards, nothing is said to be taken back.
#[tokio::test]
async fn what_cannot_be_read_back_is_not_said_to_be_taken_back() {
    let server = a_server(Answers::accepted());
    let refusing = Fake::always(media::refusing());
    let taking = std::sync::atomic::AtomicBool::new(false);
    let silent = Fake::handing(move |request| {
        use std::sync::atomic::Ordering::SeqCst;
        if request.url.ends_with(media::identity("suspend")) {
            taking.store(true, SeqCst);
        }
        let unread = taking.load(SeqCst) && request.url.ends_with(media::identity("household"));
        let answering = Arc::clone(if unread { &refusing } else { &server });
        Box::pin(async move { answering.send(&request).await })
    });
    let ran = running(
        "back-unread",
        inviting("dee", Allowance::default()),
        silent,
        our_offers,
    )
    .await;

    let made = invitation(&ran).unwrap_or_else(|| unreachable!("the offer answers"));
    assert!(made.withdrawn.is_empty() && made.suspended.is_empty());
    assert_eq!(made.not_taken_back.len(), 2);
    assert!(made
        .not_taken_back
        .iter()
        .all(|one| !one.known && one.said().contains("is not known")));
}
