use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{Metering, COUNTED_FOR, LIBRARY, UNCOUNTED_FOR};
use crate::credential::Credential;
use crate::jellyfin::Jellyfin;

const SIGN_IN: &str = "/Users/AuthenticateByName";

const SESSIONS: &str = "/Sessions";

const SIGNED_IN: &str = r#"{"AccessToken":"token","User":{"Id":"admin"}}"#;

const PLAYING: &str = r#"[
    {"UserName":"Robin","DeviceName":"The bedroom","RemoteEndPoint":"192.0.2.7","PlayState":{"PlayMethod":"DirectPlay"}},
    {"UserName":"Robin","DeviceName":"The bedroom","RemoteEndPoint":"192.0.2.7","NowPlayingItem":{"Name":"A film"},"PlayState":{"PlayMethod":"DirectPlay"}},
    {"UserName":"Robin","NowPlayingItem":{"Name":"A film"},"PlayState":{"PlayMethod":"DirectStream"}},
    {"UserName":"Robin","NowPlayingItem":{"Name":"A film"},"PlayState":{"PlayMethod":"Transcode"}},
    {"UserName":"Robin","NowPlayingItem":{"Name":"A film"},"PlayState":{"PlayMethod":"Transcode"}},
    {"UserName":"Robin","NowPlayingItem":{"Name":"A film"},"PlayState":{"PlayMethod":"Robin"}},
    {"UserName":"Robin","NowPlayingItem":{"Name":"A film"}}
]"#;

/// Each word of [`PLAYING`] that says who plays what, and where.
const NAMED: [&str; 4] = ["Robin", "The bedroom", "192.0.2.7", "A film"];

const HOLDING: &str = r#"{"MovieCount":2,"SeriesCount":1,"EpisodeCount":12,"ArtistCount":5,"SongCount":0,"AlbumCount":0,"BoxSetCount":4,"BookCount":3,"ItemCount":0}"#;

const STREAMS_PAGE: &str = "# HELP lemonfiber_jellyfin_streams How many streams Jellyfin plays now, by how each reaches its player.\n\
    # TYPE lemonfiber_jellyfin_streams gauge\n\
    lemonfiber_jellyfin_streams{method=\"direct_play\"} 1\n\
    lemonfiber_jellyfin_streams{method=\"direct_stream\"} 1\n\
    lemonfiber_jellyfin_streams{method=\"transcode\"} 2\n\
    lemonfiber_jellyfin_streams{method=\"unknown\"} 2\n";

const LIBRARY_PAGE: &str =
    "# HELP lemonfiber_jellyfin_library_items How many items Jellyfin's library holds, by kind.\n\
    # TYPE lemonfiber_jellyfin_library_items gauge\n\
    lemonfiber_jellyfin_library_items{kind=\"film\"} 2\n\
    lemonfiber_jellyfin_library_items{kind=\"series\"} 1\n\
    lemonfiber_jellyfin_library_items{kind=\"episode\"} 12\n\
    lemonfiber_jellyfin_library_items{kind=\"album\"} 0\n\
    lemonfiber_jellyfin_library_items{kind=\"song\"} 0\n\
    lemonfiber_jellyfin_library_items{kind=\"book\"} 3\n";

/// A Jellyfin answering `sessions` and `library`, and what is counted from it.
fn metering(sessions: Answer, library: Answer) -> (Arc<Fake>, Metering) {
    let fake = Fake::by_path(vec![
        (SIGN_IN, Answer::reply(200, SIGNED_IN)),
        (SESSIONS, sessions),
        (LIBRARY, library),
    ]);
    let jellyfin = Jellyfin::new(
        fake.clone(),
        "http://jellyfin:8096",
        Arc::new(Credential {
            username: "admin".to_owned(),
            password: ('a'..='p').collect(),
        }),
    );
    (fake, Metering::of(Arc::new(jellyfin)))
}

fn asked(fake: &Fake, path: &str) -> usize {
    fake.requests()
        .iter()
        .filter(|request| request.url.ends_with(path))
        .count()
}

/// Make the last count of the library older `by` that much.
async fn aged(metering: &Metering, by: Duration) {
    if let Some(counted) = metering.library.lock().await.as_mut() {
        counted.asked -= by;
    }
}

#[tokio::test]
async fn streams_are_counted_by_method_and_the_library_by_kind_naming_nobody_and_no_title() {
    let (_, metering) = metering(Answer::reply(200, PLAYING), Answer::reply(200, HOLDING));
    let page = metering.page().await.unwrap_or_default();
    assert_eq!(page, format!("{STREAMS_PAGE}{LIBRARY_PAGE}"));
    for personal in NAMED {
        assert!(PLAYING.contains(personal), "{personal}");
        assert!(!page.contains(personal), "{personal}");
    }
}

#[tokio::test]
async fn an_answer_naming_somebody_that_could_not_be_read_leaves_nothing_of_itself() {
    let cut = PLAYING.trim_end_matches(']');
    for (status, body) in [(500, PLAYING), (403, "Robin watches A film"), (200, cut)] {
        let (_, metering) = metering(Answer::reply(status, body), Answer::reply(200, HOLDING));
        assert_eq!(metering.jellyfin.streams().await, None);
        assert_eq!(metering.page().await, None);
    }
}

#[tokio::test]
async fn a_jellyfin_that_does_not_say_what_it_plays_has_no_page_and_is_asked_nothing_more() {
    for unread in [
        Answer::unreached("refused"),
        Answer::reply(500, ""),
        Answer::reply(200, "{}"),
    ] {
        let (fake, metering) = metering(unread, Answer::reply(200, HOLDING));
        assert_eq!(metering.page().await, None);
        assert_eq!(asked(&fake, LIBRARY), 0);
    }
}

#[tokio::test]
async fn a_library_that_could_not_be_counted_is_left_out_and_left_alone_for_a_while() {
    for uncounted in [
        Answer::unreached("refused"),
        Answer::reply(503, ""),
        Answer::reply(200, r#"{"MovieCount":2}"#),
    ] {
        let (fake, metering) = metering(Answer::reply(200, PLAYING), uncounted);
        for _ in 0..2 {
            assert_eq!(metering.page().await.as_deref(), Some(STREAMS_PAGE));
        }
        assert_eq!(asked(&fake, LIBRARY), 1);
        aged(&metering, UNCOUNTED_FOR).await;
        let _ = metering.page().await;
        assert_eq!(asked(&fake, LIBRARY), 2);
    }
}

#[tokio::test]
async fn the_library_is_counted_once_while_its_count_stands_and_the_streams_at_every_page() {
    let (fake, metering) = metering(Answer::reply(200, PLAYING), Answer::reply(200, HOLDING));
    for _ in 0..3 {
        assert!(metering.page().await.is_some());
    }
    aged(&metering, UNCOUNTED_FOR).await;
    assert!(metering.page().await.is_some());
    assert_eq!((asked(&fake, SESSIONS), asked(&fake, LIBRARY)), (4, 1));
    aged(&metering, COUNTED_FOR).await;
    assert!(metering.page().await.is_some());
    assert_eq!((asked(&fake, SESSIONS), asked(&fake, LIBRARY)), (5, 2));
}
