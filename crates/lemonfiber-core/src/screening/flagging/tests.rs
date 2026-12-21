use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake as Transport};

use super::{referenced, Referenced};
use crate::app::{Ctx, Outcome, Viewing};
use crate::error::codes::play;
use crate::model::{SubtitleFlagReport, SubtitleFlagging};
use crate::ports::media::Kind;
use crate::ports::service::{
    EpisodeNumbers, FoundItem, Holds, Item, ItemDetail, Medium, SubtitleFlag, SubtitleFlagged,
    SubtitlePlacement,
};
use crate::screening::viewed;
use crate::seed::run::television_at;
use crate::test_support::adapted::{answered, asked_at, refusing};
use crate::test_support::curators::{self, curating, TELEVISION};
use crate::test_support::subtitles::{self as finding, operation, watching_at};
use crate::test_support::{media, moved_household};

const TITLE: &str = "0123456789abcdef0123456789abcdef";

const SERIES_REFERENCE: i64 = 81_189;

const FILM_REFERENCE: i64 = 949;

const SECOND: EpisodeNumbers = EpisodeNumbers {
    season: 1,
    number: 2,
};

fn item(medium: Medium, reference: Option<i64>, episode: Option<EpisodeNumbers>) -> Item {
    Item {
        id: TITLE.to_owned(),
        title: "Heat".to_owned(),
        year: None,
        medium,
        holds: Holds::default(),
        reference,
        episode,
    }
}

fn shelf(answer: Answer) -> Arc<Transport> {
    Transport::by_path(vec![
        (media::serve("title"), answer),
        (
            media::identity("household"),
            media::answered(&[media::member("a7f3", "Ada", true)]),
        ),
    ])
}

fn on_the_shelf(item: Item) -> Answer {
    media::answered(&ItemDetail {
        item,
        overview: None,
        minutes: None,
        genres: Vec::new(),
        certificate: None,
        released: None,
        seasons: Vec::new(),
    })
}

fn flag(id: &str, language: &str) -> Viewing {
    Viewing::FlagSubtitle {
        member: "Ada".to_owned(),
        id: id.to_owned(),
        language: language.to_owned(),
    }
}

async fn refusal(transport: &Arc<Transport>, tag: &str, asked: Viewing) -> Option<String> {
    let ctx = moved_household(&format!("flagging-{tag}"), Arc::clone(transport));
    viewed(&ctx, asked)
        .await
        .err()
        .map(|problem| problem.code.to_string())
}

#[test]
fn a_film_is_referenced_by_its_film_reference_alone() {
    assert_eq!(
        referenced(&item(Medium::Film, Some(FILM_REFERENCE), None)),
        Some(Referenced {
            which: Kind::Movies,
            reference: FILM_REFERENCE,
            episode: None,
        })
    );
    assert_eq!(
        referenced(&item(Medium::Film, Some(FILM_REFERENCE), Some(SECOND))),
        Some(Referenced {
            which: Kind::Movies,
            reference: FILM_REFERENCE,
            episode: None,
        })
    );
}

#[test]
fn an_episode_is_referenced_by_its_series_and_its_numbers() {
    assert_eq!(
        referenced(&item(Medium::Episode, Some(SERIES_REFERENCE), Some(SECOND))),
        Some(Referenced {
            which: Kind::Tv,
            reference: SERIES_REFERENCE,
            episode: Some(SECOND),
        })
    );
}

#[test]
fn a_title_answered_without_what_names_it_is_referenced_by_nothing() {
    for unnamed in [
        item(Medium::Film, None, None),
        item(Medium::Episode, None, Some(SECOND)),
        item(Medium::Episode, Some(SERIES_REFERENCE), None),
        item(Medium::Series, Some(SERIES_REFERENCE), None),
        item(Medium::Other, Some(FILM_REFERENCE), None),
    ] {
        assert_eq!(referenced(&unnamed), None, "{unnamed:?}");
    }
}

#[tokio::test]
async fn a_flag_naming_no_title_or_no_language_is_refused_before_anything_is_asked() {
    let transport = shelf(on_the_shelf(item(Medium::Film, Some(FILM_REFERENCE), None)));

    assert_eq!(
        refusal(&transport, "no-title", flag("../Users", "en"))
            .await
            .as_deref(),
        Some("PLAY-1")
    );
    for language in ["", "EN", "eng", "xx", "en-GB", "English", "Klingon"] {
        assert_eq!(
            refusal(&transport, "no-language", flag(TITLE, language))
                .await
                .as_deref(),
            Some("PLAY-20"),
            "{language}"
        );
    }
    assert!(transport.requests().is_empty());
}

#[tokio::test]
async fn a_title_off_the_members_shelf_is_refused_as_absent() {
    let transport = shelf(media::answered(&Option::<ItemDetail>::None));

    assert_eq!(
        refusal(&transport, "off-shelf", flag(TITLE, "en"))
            .await
            .as_deref(),
        Some("PLAY-2")
    );
}

#[tokio::test]
async fn a_title_is_read_from_the_shelf_of_the_member_who_flags() {
    let transport = shelf(on_the_shelf(item(Medium::Film, None, None)));

    let _ = refusal(&transport, "as-member", flag(TITLE, "en")).await;

    let asked = media::served(&transport.requests(), "title");
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked
            .first()
            .and_then(|one| one.get("member"))
            .and_then(serde_json::Value::as_str),
        Some("a7f3")
    );
}

#[tokio::test]
async fn a_title_with_no_reference_or_no_finder_is_refused_naming_no_reason() {
    for (tag, unflaggable) in [
        ("no-reference", item(Medium::Film, None, None)),
        (
            "a-series",
            item(Medium::Series, Some(SERIES_REFERENCE), None),
        ),
        ("no-finder", item(Medium::Film, Some(FILM_REFERENCE), None)),
    ] {
        let transport = shelf(on_the_shelf(unflaggable));
        let ctx = moved_household(&format!("flagging-{tag}"), Arc::clone(&transport));

        let problem = viewed(&ctx, flag(TITLE, "en")).await.err();

        assert_eq!(
            problem.as_ref().map(|problem| problem.code.to_string()),
            Some("PLAY-21".to_owned()),
            "{tag}"
        );
        assert_eq!(
            problem.map(|problem| problem.summary.clone()),
            Some("That subtitle was not flagged".to_owned()),
            "{tag}"
        );
    }
}

#[tokio::test]
async fn a_flag_with_no_server_an_unknown_member_or_a_silent_server_is_refused() {
    let unset = crate::test_support::a_context().build();
    assert_eq!(
        viewed(&unset, flag(TITLE, "en"))
            .await
            .err()
            .map(|problem| problem.code),
        Some(play::NOTHING_TO_PLAY_FROM)
    );

    let nobody_named = Transport::by_path(vec![(
        media::identity("household"),
        media::answered(&[media::member("b8e4", "Bo", true)]),
    )]);
    assert_eq!(
        refusal(&nobody_named, "unknown-member", flag(TITLE, "en")).await,
        Some(play::NOT_IN_THE_HOUSEHOLD.to_string())
    );
    assert!(media::served(&nobody_named.requests(), "title").is_empty());

    let silent = shelf(Answer::reply(500, ""));
    assert_eq!(
        refusal(&silent, "silent", flag(TITLE, "en")).await,
        Some(play::SERVER_SILENT.to_string())
    );
}

fn finding_for_the_household(name: &str) -> Ctx {
    curators::reaching(
        moved_household(name, Transport::by_path(Vec::new())),
        &[media::MOVED, TELEVISION, finding::MOVED],
    )
}

/// The media server holding the episode on Ada's shelf, the curator filing its series and
/// the finder answering that it placed an English subtitle for it.
fn placed_for_the_episode(ctx: &Ctx) -> Arc<Transport> {
    let (host, port) = television_at(ctx);
    Transport::by_path(vec![
        (
            media::serve("title"),
            on_the_shelf(item(Medium::Episode, Some(SERIES_REFERENCE), Some(SECOND))),
        ),
        (
            media::identity("household"),
            media::answered(&[media::member("a7f3", "Ada", true)]),
        ),
        (
            curating(TELEVISION, "library"),
            answered(&[FoundItem {
                id: crate::ports::service::CuratorId::integer(2),
                title: "Heat".to_owned(),
                year: None,
                monitored: true,
                has_file: Some(true),
                reference: Some(SERIES_REFERENCE),
            }]),
        ),
        (operation("watching"), answered(&watching_at(&host, port))),
        (
            operation("placed"),
            answered(&[SubtitlePlacement {
                language: "en".to_owned(),
                provider: "podnapisi".to_owned(),
                file: "/data/media/tv/Heat/Season 01/Heat - S01E02.en.srt".to_owned(),
            }]),
        ),
        (
            operation("flag"),
            answered(&SubtitleFlagged::Unreplaced {
                why: "no provider had another".to_owned(),
            }),
        ),
        ("", refusing()),
    ])
}

#[tokio::test]
async fn a_flag_on_an_episode_the_finder_placed_a_subtitle_for_is_answered_as_being_looked_for() {
    let ctx = finding_for_the_household("flagging-looked-for");
    let http = placed_for_the_episode(&ctx);

    let outcome = viewed(&ctx.with_http(http.clone()), flag(TITLE, "en")).await;

    assert_eq!(
        outcome.ok(),
        Some(Outcome::SubtitleFlagged(SubtitleFlagReport {
            id: TITLE.to_owned(),
            language: "en".to_owned(),
            flagged: SubtitleFlagging::Looking,
            rehearsed: false,
        }))
    );
    assert_eq!(media::served(&http.requests(), "title").len(), 1);
}

#[tokio::test]
async fn a_flag_naming_a_household_language_by_name_flags_that_language() {
    let ctx = finding_for_the_household("flagging-named");
    crate::test_support::settings_recorded(
        &ctx,
        &[(crate::settings::own::SUBTITLE_LANGUAGES, "nl,en")],
    );
    let http = placed_for_the_episode(&ctx);

    let outcome = viewed(&ctx.with_http(http.clone()), flag(TITLE, "English")).await;

    assert_eq!(
        outcome.ok(),
        Some(Outcome::SubtitleFlagged(SubtitleFlagReport {
            id: TITLE.to_owned(),
            language: "English".to_owned(),
            flagged: SubtitleFlagging::Looking,
            rehearsed: false,
        }))
    );
    let flagged: Vec<SubtitleFlag> = asked_at(&http.requests(), operation("flag"))
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("flag")?.clone()).ok())
        .collect();
    assert_eq!(
        flagged
            .iter()
            .map(|flag| flag.placement.language.as_str())
            .collect::<Vec<_>>(),
        ["en"]
    );
}

#[tokio::test]
async fn a_flag_naming_a_language_the_household_does_not_want_is_refused_before_anything_is_asked()
{
    let ctx = finding_for_the_household("flagging-unwanted");
    crate::test_support::settings_recorded(
        &ctx,
        &[(crate::settings::own::SUBTITLE_LANGUAGES, "nl")],
    );
    let http = placed_for_the_episode(&ctx);

    let refused = viewed(&ctx.with_http(http.clone()), flag(TITLE, "English"))
        .await
        .err()
        .map(|problem| problem.code.to_string());

    assert_eq!(refused.as_deref(), Some("PLAY-20"));
    assert!(http.requests().is_empty());
}
