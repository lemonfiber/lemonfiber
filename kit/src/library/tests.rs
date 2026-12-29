use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::media::TitleKind;
use lemonfiber_ports::service::Failure;

use super::{has_item, rescan};
use crate::testing::{server, BASE, SIGNED_IN};

fn asked(fake: &Fake) -> Vec<(Method, String)> {
    fake.requests()
        .into_iter()
        .skip(1)
        .map(|request| (request.method, request.url))
        .collect()
}

#[tokio::test]
async fn a_title_is_held_where_a_name_of_its_kind_holds_the_term_whatever_its_case() {
    for (kind, types, held) in [
        (TitleKind::Tv, "Series", true),
        (TitleKind::Movies, "Movie", false),
        (TitleKind::Music, "MusicAlbum,MusicArtist", false),
        (TitleKind::Books, "Book,AudioBook", false),
        (TitleKind::Audiobooks, "AudioBook", false),
    ] {
        let fake = Fake::in_turn(vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, r#"{"Items":[{"Name":"The Expanse"},{"Name":"Dune"}]}"#),
        ]);
        let term = if held { "EXPANSE" } else { "leviathan" };
        assert_eq!(has_item(&server(&fake), kind, term).await.ok(), Some(held));
        assert_eq!(
            asked(&fake),
            [(
                Method::Get,
                format!("{BASE}/Items?Recursive=true&IncludeItemTypes={types}")
            )]
        );
    }
}

#[tokio::test]
async fn a_kind_the_server_files_nothing_under_is_never_held_and_never_asked() {
    let fake = Fake::silent();
    for kind in [TitleKind::Comics, TitleKind::Podcasts] {
        assert_eq!(has_item(&server(&fake), kind, "x").await.ok(), Some(false));
    }
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn a_library_that_cannot_be_read_is_refused() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "not json"),
    ]);
    assert!(matches!(
        has_item(&server(&fake), TitleKind::Tv, "x").await,
        Err(Failure::Refused { .. })
    ));
    let unasked = Fake::silent();
    assert!(matches!(
        has_item(&server(&unasked), TitleKind::Tv, "x").await,
        Err(Failure::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_rescan_is_asked_of_the_server_and_its_refusal_carried() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(204, ""),
        Answer::reply(500, ""),
    ]);
    let client = server(&fake);
    assert!(rescan(&client).await.is_ok());
    assert!(matches!(
        rescan(&client).await,
        Err(Failure::Refused { .. })
    ));
    assert_eq!(
        asked(&fake),
        [
            (Method::Post, format!("{BASE}/Library/Refresh")),
            (Method::Post, format!("{BASE}/Library/Refresh")),
        ]
    );
    let unasked = Fake::silent();
    assert!(rescan(&server(&unasked)).await.is_err());
}
