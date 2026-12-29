use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::service::{Failure, Medium, Playback};

use super::{playing, SESSIONS};
use crate::testing::{server, BASE, SIGNED_IN};

const SESSIONS_HELD: &str = r#"[
  {"UserId":"u1","UserName":"Ann","DeviceName":"TV","PlayState":{"IsPaused":true},
   "NowPlayingItem":{"Name":"The Target","SeriesName":"The Wire","ParentIndexNumber":1,
     "IndexNumber":1,"Type":"Episode"}},
  {"UserId":"u2","UserName":"Bo","DeviceName":"Phone",
   "NowPlayingItem":{"Name":"Heat","Type":"Movie"}},
  {"UserId":"u2","UserName":"Bo","DeviceName":"Tablet",
   "NowPlayingItem":{"Name":"The Wire","Type":"Series"}},
  {"UserId":"u3","UserName":"Cy","DeviceName":"Radio",
   "NowPlayingItem":{"Name":"Kid A","Type":"MusicAlbum"}},
  {"UserId":"u4","UserName":"Di","DeviceName":"Idle"}
]"#;

fn listing() -> std::sync::Arc<Fake> {
    Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, SESSIONS_HELD),
    ])
}

#[tokio::test]
async fn every_session_playing_something_is_read_and_an_idle_one_is_not() {
    let fake = listing();
    let played = playing(&server(&fake), None).await;
    assert_eq!(
        played.ok().map(|played| played
            .into_iter()
            .map(|playback| (playback.member_id, playback.medium, playback.paused))
            .collect::<Vec<_>>()),
        Some(vec![
            ("u1".to_owned(), Medium::Series, true),
            ("u2".to_owned(), Medium::Film, false),
            ("u2".to_owned(), Medium::Series, false),
            ("u3".to_owned(), Medium::Other, false),
        ])
    );
    assert!(fake
        .requests()
        .last()
        .is_some_and(|request| request.url == format!("{BASE}{SESSIONS}")));
}

#[tokio::test]
async fn a_member_named_is_shown_only_their_own_with_every_detail() {
    let fake = listing();
    let played = playing(&server(&fake), Some("u1")).await;
    assert_eq!(
        played.ok(),
        Some(vec![Playback {
            member_id: "u1".to_owned(),
            member: "Ann".to_owned(),
            title: "The Target".to_owned(),
            series: Some("The Wire".to_owned()),
            season: Some(1),
            episode: Some(1),
            medium: Medium::Series,
            paused: true,
            device: "TV".to_owned(),
        }])
    );
}

#[tokio::test]
async fn sessions_that_cannot_be_read_are_refused() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "{}"),
    ]);
    assert!(matches!(
        playing(&server(&fake), None).await,
        Err(Failure::Refused { .. })
    ));
}
