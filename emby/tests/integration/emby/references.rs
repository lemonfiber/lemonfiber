use super::{reader, MEMBER, SIGNED_IN};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{EpisodeNumbers, Medium, Screening as _};

/// `GET /Items?Recursive=true&IncludeItemTypes=Movie,Series&Fields=ProductionYear,ProviderIds` as
/// the pinned Emby Server 4.11.0.19 answered it holding Sintel and Firefly:
/// `docker.io/emby/embyserver@sha256:cc19db1b53db4874143d4356bb5e1cdd6dac590f2818c02898d346dee3e460c7`.
/// Asked without `ProviderIds` in `Fields`, that server answers no `ProviderIds` at all.
const HOLDINGS: &str = include_str!("recorded/holdings.json");

/// `GET /Items?Ids={id}&Fields=…,ProviderIds` of that Emby for the episode Firefly S01E02.
const EPISODE: &str = include_str!("recorded/episode.json");

/// `GET /Items?Ids={id}&Fields=…,ProviderIds` of that Emby for the series Firefly.
const SERIES: &str = include_str!("recorded/series.json");

/// `GET /Items?Ids={id}&Fields=…,ProviderIds` of that Emby for the film Sintel.
const FILM: &str = include_str!("recorded/film.json");

const DETAILED: &str =
    "Fields=Overview%2CGenres%2COfficialRating%2CPremiereDate%2CProductionYear%2CProviderIds";

fn asked(fake: &Fake) -> Vec<(Method, String)> {
    fake.requests()
        .into_iter()
        .skip(1)
        .map(|request| (request.method, request.url))
        .collect()
}

#[tokio::test]
async fn holdings_answer_a_film_by_its_tmdb_id_and_a_series_by_its_tvdb_id() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, HOLDINGS),
    ]);
    let held = reader(&fake).holdings(None, 25).await;
    let read: Option<Vec<_>> = held.ok().map(|all| {
        all.into_iter()
            .map(|one| (one.medium, one.reference, one.episode))
            .collect()
    });
    assert_eq!(
        read,
        Some(vec![
            (Medium::Film, Some(45_745), None),
            (Medium::Series, Some(78_874), None),
        ])
    );
}

#[tokio::test]
async fn an_episode_is_answered_by_its_series_tvdb_id_and_its_numbers() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, EPISODE),
        Answer::reply(200, SERIES),
    ]);
    let title = reader(&fake).title(Some(MEMBER), "11").await;
    let read = title
        .ok()
        .flatten()
        .map(|title| (title.item.medium, title.item.reference, title.item.episode));
    assert_eq!(
        read,
        Some((
            Medium::Episode,
            Some(78_874),
            Some(EpisodeNumbers {
                season: 1,
                number: 2
            })
        ))
    );
    assert_eq!(
        asked(&fake),
        vec![
            (
                Method::Get,
                format!("http://127.0.0.1:8096/Items?Ids=11&{DETAILED}&UserId={MEMBER}")
            ),
            (
                Method::Get,
                format!("http://127.0.0.1:8096/Items?Ids=9&{DETAILED}&UserId={MEMBER}")
            ),
        ]
    );
}

#[tokio::test]
async fn an_episode_whose_series_is_not_answered_has_no_reference() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, EPISODE),
        Answer::reply(200, r#"{"Items":[]}"#),
    ]);
    let title = reader(&fake).title(None, "11").await;
    let read = title
        .ok()
        .flatten()
        .map(|title| (title.item.reference, title.item.episode.is_some()));
    assert_eq!(read, Some((None, true)));
}

#[tokio::test]
async fn an_episode_whose_series_is_a_film_has_no_reference() {
    let film_as_nine = FILM.replace(r#""Id":"8""#, r#""Id":"9""#);
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, EPISODE),
        Answer::reply(200, film_as_nine),
    ]);
    let title = reader(&fake).title(None, "11").await;
    assert_eq!(
        title.ok().flatten().map(|title| title.item.reference),
        Some(None)
    );
}

#[tokio::test]
async fn a_film_title_is_answered_by_its_tmdb_id_alone() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, FILM),
    ]);
    let title = reader(&fake).title(None, "8").await;
    let read = title
        .ok()
        .flatten()
        .map(|title| (title.item.medium, title.item.reference, title.item.episode));
    assert_eq!(read, Some((Medium::Film, Some(45_745), None)));
    assert_eq!(asked(&fake).len(), 1);
}

#[tokio::test]
async fn a_series_title_lends_its_tvdb_id_to_each_of_its_episodes() {
    let seasons = r#"{"Items":[{"Id":"10","Name":"Season 1","IndexNumber":1,"Type":"Season","IsFolder":true}]}"#;
    let episodes = r#"{"Items":[{"Id":"11","Name":"Firefly S01E02","SeasonId":"10","ParentIndexNumber":1,"IndexNumber":2,"Type":"Episode"}]}"#;
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, SERIES),
        Answer::reply(200, seasons),
        Answer::reply(200, episodes),
    ]);
    let title = reader(&fake).title(None, "9").await.ok().flatten();
    assert_eq!(
        title
            .as_ref()
            .map(|title| (title.item.reference, title.item.episode)),
        Some((Some(78_874), None))
    );
    let held: Vec<_> = title
        .into_iter()
        .flat_map(|title| title.seasons)
        .flat_map(|season| season.episodes)
        .map(|episode| (episode.number, episode.item.reference, episode.item.episode))
        .collect();
    assert_eq!(
        held,
        vec![(
            Some(2),
            Some(78_874),
            Some(EpisodeNumbers {
                season: 1,
                number: 2
            })
        )]
    );
}

#[tokio::test]
async fn an_episode_naming_no_series_answers_no_reference_and_asks_nothing_more() {
    let seriesless = EPISODE.replace("\"SeriesId\"", "\"Elsewhere\"");
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, seriesless),
    ]);
    let title = reader(&fake).title(None, "11").await;
    assert_eq!(
        title
            .ok()
            .flatten()
            .map(|title| (title.item.reference, title.item.episode.is_some())),
        Some((None, true))
    );
    assert_eq!(asked(&fake).len(), 1);
}
