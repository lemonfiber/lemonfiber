use std::sync::Arc;

use lemonfiber_ports::serving::{Answering as _, Asked};
use tokio::net::TcpListener;

use super::super::{answering, keep, valued, Answered, Kept, KEPT};
use super::{asked_in_the_clear, two_hosts};

fn heard(host: Option<&str>, path: &str, query: &str, status: Option<u16>) -> Asked {
    Asked {
        host: host.map(str::to_owned),
        method: "GET".to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        accept: Some("application/xml".to_owned()),
        status,
    }
}

#[tokio::test]
async fn a_stand_in_keeps_each_request_it_is_asked_with_what_it_answered() {
    let listener = TcpListener::bind("127.0.0.1:0").await.ok();
    let at = listener.as_ref().and_then(|held| held.local_addr().ok());
    let Some((listener, at)) = listener.zip(at) else {
        return;
    };
    let accepted = futures_util::stream::unfold(listener, |listener| async move {
        Some((listener.accept().await.map(|(stream, _)| stream), listener))
    });
    let kept = Arc::new(Kept::default());
    let answered = Answered {
        task: tokio::spawn(answering(
            Box::pin(accepted),
            Arc::new(two_hosts(None)),
            None,
            Arc::clone(&kept),
        )),
        port: at.port(),
        kept,
    };

    for asked in [
        "GET /api?mode=version HTTP/1.1\r\nHost: api.example.org\r\nAccept: application/xml\r\n\r\n",
        "GET /nowhere HTTP/1.1\r\nACCEPT:application/xml\r\nHost: api.example.org:8080\r\n\r\n",
        "GET /api?mode=version HTTP/1.1\r\nHost: else.example.org\r\nAccept: application/xml\r\n\r\n",
    ] {
        let _ = asked_in_the_clear(at, asked.as_bytes()).await;
    }

    assert_eq!(answered.port(), at.port());
    assert_eq!(
        answered.asked(),
        vec![
            heard(Some("api.example.org"), "/api", "mode=version", Some(200)),
            heard(Some("api.example.org"), "/nowhere", "", Some(404)),
            heard(Some("else.example.org"), "/api", "mode=version", None),
        ]
    );
}

#[test]
fn a_stand_in_keeps_only_the_last_requests_it_was_asked() {
    let kept = Kept::default();
    for at in 0..=KEPT {
        keep(&kept, heard(None, &format!("/{at}"), "", Some(200)));
    }
    let kept = kept.into_inner().unwrap_or_default();
    assert_eq!(kept.len(), KEPT);
    assert_eq!(kept.front().map(|one| one.path.as_str()), Some("/1"));
    assert_eq!(
        kept.back().map(|one| one.path.clone()),
        Some(format!("/{KEPT}"))
    );
}

#[test]
fn a_header_is_read_by_its_name_whatever_its_case() {
    assert_eq!(
        valued(b"Accept: application/json\r\n", "accept"),
        Some("application/json".to_owned())
    );
    assert_eq!(valued(b"X-Accept: text/xml\r\n", "accept"), None);
    assert_eq!(valued(b"no header here\r\n", "accept"), None);
}

#[test]
fn what_a_request_was_asked_with_in_its_query_is_never_printed_by_debug() {
    let asked = heard(Some("plex.tv"), "/api", "X-Plex-Token=the-key", Some(200));
    let printed = format!("{asked:?}");
    assert!(!printed.contains("the-key"));
    assert!(printed.contains("plex.tv"));
}
