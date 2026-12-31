//! What a play is of, asked of the media server while it plays.

use super::naming::heard_with;
use super::*;

/// The film played as the media server holds it, called `title`.
fn held(title: &str) -> serde_json::Value {
    let detail = crate::ports::service::ItemDetail {
        item: crate::ports::service::Item {
            id: "sintel".to_owned(),
            title: title.to_owned(),
            year: Some(2010),
            medium: crate::ports::service::Medium::Film,
            holds: crate::ports::service::Holds::default(),
            reference: Some(45_745),
            episode: None,
        },
        overview: None,
        minutes: Some(15),
        genres: Vec::new(),
        certificate: None,
        released: None,
        seasons: Vec::new(),
    };
    serde_json::to_value(detail).unwrap_or_default()
}

#[tokio::test]
async fn a_play_keeps_what_the_media_server_placed_it_as_when_it_played() {
    let title = super::super::item().title;
    for (name, answer, reference) in [
        ("playback-placed", answered(&held(&title)), Some(45_745)),
        ("playback-placed-other", answered(&held("Another")), None),
        ("playback-placed-not", Answer::reply(500, ""), None),
    ] {
        let (_project, mut ctx) = reporting(name, playing());
        let sessions = [session(300, false)];
        heard_with(&mut ctx, 0, &sessions, answer).await;
        heard_with(&mut ctx, 30, &sessions, Answer::reply(500, "")).await;
        let day = record::day(&ctx, ctx.today()).unwrap_or_default();
        let kept: Vec<_> = day.plays.values().map(|play| play.reference).collect();
        assert_eq!(kept, [reference], "{name}");
    }
}
