use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::testing::{older, stack, television_at};
use super::{Referenced, Unflagged, flag_subtitle};
use crate::app::Ctx;
use crate::model::SubtitleFlagging;
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, EpisodeNumbers, FoundItem, SubtitleFlag, SubtitleFlagged, SubtitlePlacement,
    SubtitledItem,
};
use crate::test_support::adapted::{answered, asked_at, refusing};
use crate::test_support::curators::{TELEVISION, curating};
use crate::test_support::subtitles::{operation, unsupported, watching_at};

const SERIES: i64 = 81_189;

const SECOND: EpisodeNumbers = EpisodeNumbers {
    season: 1,
    number: 2,
};

const EPISODE: Referenced = Referenced {
    which: Kind::Tv,
    reference: SERIES,
    episode: Some(SECOND),
};

fn filed(held: &[(i64, Option<i64>)]) -> Answer {
    let found: Vec<FoundItem> = held
        .iter()
        .map(|(id, reference)| FoundItem {
            id: crate::ports::service::CuratorId::integer(*id),
            title: format!("title {id}"),
            year: None,
            monitored: true,
            has_file: Some(true),
            reference: *reference,
        })
        .collect();
    answered(&found)
}

fn placement(language: &str) -> SubtitlePlacement {
    SubtitlePlacement {
        language: language.to_owned(),
        provider: "podnapisi".to_owned(),
        file: format!("/data/media/tv/Show/Season 01/Show - S01E02.{language}.srt"),
    }
}

fn replaced() -> Answer {
    answered(&SubtitleFlagged::Unreplaced {
        why: "no provider had another".to_owned(),
    })
}

struct Finder {
    watching: Answer,
    library: Answer,
    placed: Answer,
    flagged: Answer,
}

impl Finder {
    fn of(ctx: &Ctx, library: Answer, placed: Answer) -> Self {
        let (host, port) = television_at(ctx);
        Self {
            watching: answered(&watching_at(&host, port)),
            library,
            placed,
            flagged: replaced(),
        }
    }

    fn http(self) -> Arc<Fake> {
        Fake::by_path(vec![
            (curating(TELEVISION, "library"), self.library),
            (operation("watching"), self.watching),
            (operation("placed"), self.placed),
            (operation("flag"), self.flagged),
            ("", refusing()),
        ])
    }
}

async fn flagged(
    ctx: &Ctx,
    http: &Arc<Fake>,
    wanted: Referenced,
) -> Result<SubtitleFlagging, Unflagged> {
    flag_subtitle(&ctx.clone().with_http(http.clone()), wanted, "en").await
}

fn asked_placed(http: &Fake) -> Vec<SubtitledItem> {
    asked_at(&http.requests(), operation("placed"))
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("item")?.clone()).ok())
        .collect()
}

fn asked_flags(http: &Fake) -> Vec<SubtitleFlag> {
    asked_at(&http.requests(), operation("flag"))
        .into_iter()
        .filter_map(|asked| serde_json::from_value(asked.get("flag")?.clone()).ok())
        .collect()
}

fn the_episode(id: i64) -> SubtitledItem {
    SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(id),
        episode: Some(SECOND),
    }
}

#[tokio::test]
async fn the_episode_filed_under_the_reference_has_each_subtitle_in_the_language_flagged() {
    let ctx = stack("flagging-episode");
    let http = Finder::of(
        &ctx,
        filed(&[(1, Some(7)), (2, Some(SERIES)), (3, None)]),
        answered(&[placement("nl"), placement("en")]),
    )
    .http();

    assert_eq!(
        flagged(&ctx, &http, EPISODE).await,
        Ok(SubtitleFlagging::Looking)
    );
    assert_eq!(asked_placed(&http), [the_episode(2)]);
    assert_eq!(
        asked_flags(&http),
        [SubtitleFlag {
            item: the_episode(2),
            placement: placement("en"),
        }]
    );
}

#[tokio::test]
async fn nothing_placed_in_the_language_is_answered_as_none_placed_and_flags_nothing() {
    let ctx = stack("flagging-none-placed");
    let http = Finder::of(
        &ctx,
        filed(&[(2, Some(SERIES))]),
        answered(&[placement("nl")]),
    )
    .http();

    assert_eq!(
        flagged(&ctx, &http, EPISODE).await,
        Ok(SubtitleFlagging::NonePlaced)
    );
    assert!(asked_flags(&http).is_empty());
}

#[tokio::test]
async fn a_rehearsal_asks_what_was_placed_and_flags_nothing() {
    let mut ctx = stack("flagging-rehearsed");
    ctx.dry_run = true;
    let http = Finder::of(
        &ctx,
        filed(&[(2, Some(SERIES))]),
        answered(&[placement("en")]),
    )
    .http();

    assert_eq!(
        flagged(&ctx, &http, EPISODE).await,
        Ok(SubtitleFlagging::Looking)
    );
    assert_eq!(asked_placed(&http), [the_episode(2)]);
    assert!(asked_flags(&http).is_empty());
}

#[tokio::test]
async fn no_item_or_more_than_one_under_the_reference_flags_nothing() {
    for (tag, library) in [
        ("flagging-unfiled", filed(&[(1, Some(7)), (3, None)])),
        (
            "flagging-twice",
            filed(&[(1, Some(SERIES)), (2, Some(SERIES))]),
        ),
        ("flagging-unread", refusing()),
    ] {
        let ctx = stack(tag);
        let http = Finder::of(&ctx, library, answered(&[placement("en")])).http();

        assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged), "{tag}");
        assert!(asked_placed(&http).is_empty(), "{tag}");
        assert!(asked_flags(&http).is_empty(), "{tag}");
    }
}

#[tokio::test]
async fn an_item_its_curator_files_by_text_is_not_flagged_through_an_older_finder() {
    let ctx = older("flagging-text-id");
    let library = answered(&[FoundItem {
        id: CuratorId::from("5f0c3b8e"),
        title: "title".to_owned(),
        year: None,
        monitored: true,
        has_file: Some(true),
        reference: Some(SERIES),
    }]);
    let http = Finder::of(&ctx, library, answered(&[placement("en")])).http();

    assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged));
    assert_eq!(
        asked_at(&http.requests(), curating(TELEVISION, "library")).len(),
        1
    );
    assert!(asked_placed(&http).is_empty());
    assert!(asked_flags(&http).is_empty());
}

#[tokio::test]
async fn a_curator_the_finder_does_not_watch_there_is_never_read() {
    let ctx = stack("flagging-elsewhere");
    let mut finder = Finder::of(
        &ctx,
        filed(&[(2, Some(SERIES))]),
        answered(&[placement("en")]),
    );
    finder.watching = answered(&watching_at("elsewhere", 1));
    let http = finder.http();

    assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged));
    assert!(asked_at(&http.requests(), curating(TELEVISION, "library")).is_empty());
    assert!(asked_placed(&http).is_empty());
}

#[tokio::test]
async fn a_film_is_looked_for_only_among_curators_filing_films() {
    let ctx = stack("flagging-film");
    let http = Finder::of(
        &ctx,
        filed(&[(2, Some(SERIES))]),
        answered(&[placement("en")]),
    )
    .http();
    let film = Referenced {
        which: Kind::Movies,
        reference: SERIES,
        episode: None,
    };

    assert_eq!(flagged(&ctx, &http, film).await, Err(Unflagged));
    assert!(asked_at(&http.requests(), curating(TELEVISION, "library")).is_empty());
}

#[tokio::test]
async fn a_finder_that_cannot_act_on_one_episode_or_refuses_the_flag_flags_nothing() {
    let ctx = stack("flagging-unsupported");
    let http = Finder::of(&ctx, filed(&[(2, Some(SERIES))]), unsupported()).http();
    assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged));
    assert!(asked_flags(&http).is_empty());

    let ctx = stack("flagging-refused");
    let mut finder = Finder::of(
        &ctx,
        filed(&[(2, Some(SERIES))]),
        answered(&[placement("en")]),
    );
    finder.flagged = refusing();
    let http = finder.http();
    assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged));
    assert_eq!(asked_flags(&http).len(), 1);
}

#[tokio::test]
async fn a_curator_with_an_answer_kept_against_it_is_not_read_again() {
    let ctx = stack("flagging-kept");
    let http = Finder::of(
        &ctx,
        Answer::reply(200, r#"{"outside":"the contract"}"#),
        answered(&[placement("en")]),
    )
    .http();
    let library = |http: &Fake| asked_at(&http.requests(), curating(TELEVISION, "library")).len();

    assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged));
    let read = library(&http);
    assert_eq!(flagged(&ctx, &http, EPISODE).await, Err(Unflagged));

    assert_eq!((read, library(&http)), (1, 1));
    assert!(asked_placed(&http).is_empty());
}
