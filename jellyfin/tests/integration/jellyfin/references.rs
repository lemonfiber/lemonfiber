use super::{reader, SIGNED_IN};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{EpisodeNumbers, Medium, Screening as _};

/// `GET /Items?Recursive=true&IncludeItemTypes=Movie,Series&Fields=ProviderIds` as the pinned
/// Jellyfin 10.11.11 answered it holding Sintel and Firefly:
/// `docker.io/jellyfin/jellyfin@sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db`.
/// Each recording here keeps the fields this adapter reads, as that server answered them.
const HOLDINGS: &str = include_str!("recorded/holdings.json");

/// `GET /Items/{id}` of that Jellyfin for the episode Firefly S01E02, whose own `Tvdb` is the
/// episode's and not its series'.
const EPISODE: &str = include_str!("recorded/episode.json");

/// `GET /Items/{id}` of that Jellyfin for the series Firefly.
const SERIES: &str = include_str!("recorded/series.json");

/// `GET /Items/{id}` of that Jellyfin for the film Sintel.
const FILM: &str = include_str!("recorded/film.json");

const EPISODE_ID: &str = "7b4243f689a27567a901ba469b2a3f1f";

const SERIES_ID: &str = "4967ded04300eee44fecd77b377b5f11";

const FILM_ID: &str = "fc5f8ea1254865829ca2c9099ed49126";

const MEMBER: &str = "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3";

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
    let held = reader(&fake).holdings(Some(MEMBER), 25).await;
    let read: Option<Vec<_>> = held.ok().map(|all| {
        all.into_iter()
            .map(|one| (one.medium, one.reference, one.episode))
            .collect()
    });
    assert_eq!(
        read,
        Some(vec![
            (Medium::Series, Some(78_874), None),
            (Medium::Film, Some(45_745), None),
        ])
    );
    assert!(asked(&fake)
        .iter()
        .all(|(_, url)| url.ends_with("&Fields=ProviderIds")));
}

#[tokio::test]
async fn an_episode_is_answered_by_its_series_tvdb_id_and_its_numbers() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, EPISODE),
        Answer::reply(200, SERIES),
    ]);
    let title = reader(&fake).title(Some(MEMBER), EPISODE_ID).await;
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
                format!("http://127.0.0.1:8096/Items/{EPISODE_ID}?userId={MEMBER}")
            ),
            (
                Method::Get,
                format!("http://127.0.0.1:8096/Items/{SERIES_ID}?userId={MEMBER}")
            ),
        ]
    );
}

#[tokio::test]
async fn an_episode_whose_series_is_absent_answers_no_reference() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, EPISODE),
        Answer::reply(404, ""),
    ]);
    let title = reader(&fake).title(None, EPISODE_ID).await;
    let read = title
        .ok()
        .flatten()
        .map(|title| (title.item.reference, title.item.episode.is_some()));
    assert_eq!(read, Some((None, true)));
}

#[tokio::test]
async fn an_episode_named_as_a_series_of_a_film_answers_no_reference() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, EPISODE),
        Answer::reply(200, FILM),
    ]);
    let title = reader(&fake).title(None, EPISODE_ID).await;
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
    let title = reader(&fake).title(None, FILM_ID).await;
    let read = title
        .ok()
        .flatten()
        .map(|title| (title.item.medium, title.item.reference, title.item.episode));
    assert_eq!(read, Some((Medium::Film, Some(45_745), None)));
    assert_eq!(asked(&fake).len(), 1);
}

#[tokio::test]
async fn a_series_title_lends_its_tvdb_id_to_each_of_its_episodes() {
    let seasons = r#"{"Items":[{"Id":"5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e","Name":"Season 1","Type":"Season","IndexNumber":1}]}"#;
    let episodes = format!(
        r#"{{"Items":[{{"Id":"{EPISODE_ID}","Name":"Bushwhacked","Type":"Episode","SeasonId":"5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e","ParentIndexNumber":1,"IndexNumber":2,"ProviderIds":{{"Tvdb":"297990"}}}}]}}"#
    );
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, SERIES),
        Answer::reply(200, seasons),
        Answer::reply(200, episodes),
    ]);
    let title = reader(&fake).title(None, SERIES_ID).await.ok().flatten();
    let series = title
        .as_ref()
        .map(|title| (title.item.reference, title.item.episode));
    assert_eq!(series, Some((Some(78_874), None)));
    let held: Vec<_> = title
        .into_iter()
        .flat_map(|title| title.seasons)
        .map(|season| {
            (
                season.number,
                season
                    .episodes
                    .into_iter()
                    .map(|episode| (episode.number, episode.item.reference, episode.item.episode))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        held,
        vec![(
            Some(1),
            vec![(
                Some(2),
                Some(78_874),
                Some(EpisodeNumbers {
                    season: 1,
                    number: 2
                })
            )]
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
    let title = reader(&fake).title(None, EPISODE_ID).await;
    assert_eq!(
        title
            .ok()
            .flatten()
            .map(|title| (title.item.reference, title.item.episode.is_some())),
        Some((None, true))
    );
    assert_eq!(asked(&fake).len(), 1);
}
