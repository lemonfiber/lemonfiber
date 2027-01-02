//! `subtitles.fetch` across its contract: one script run against a subtitle finder in
//! process and through the contract, which must answer alike and be told alike.

use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{
    ChosenProviders, Finding, SubtitleFlag, SubtitleLanguages, SubtitlePlacement, SubtitledItem,
    Subtitles, Watched,
};

use super::{crosses_alike, fetch};

/// Every operation of the capability, each answer written down.
async fn script<S: Subtitles + Finding>(finder: &S) -> Vec<String> {
    let watched = Watched {
        which: Kind::Movies,
        host: "films".to_owned(),
        port: 7878,
        api_key: "films-key".to_owned(),
    };
    let item = SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(1),
        episode: None,
    };
    let flag = SubtitleFlag {
        item: item.clone(),
        placement: SubtitlePlacement {
            language: "en".to_owned(),
            provider: "opensubtitlescom".to_owned(),
            file: "/data/media/tv/Show/Season 01/Show - S01E01.en.srt".to_owned(),
        },
    };
    vec![
        format!("{:?}", finder.watching(Kind::Tv).await),
        format!("{:?}", finder.watching(Kind::Movies).await),
        format!("{:?}", finder.watch(&watched).await),
        format!(
            "{:?}",
            finder
                .languages(&SubtitleLanguages {
                    codes: vec!["en".to_owned(), "nl".to_owned()],
                })
                .await
        ),
        format!("{:?}", finder.held_languages().await),
        format!("{:?}", finder.providers().await),
        format!(
            "{:?}",
            finder
                .use_providers(&ChosenProviders {
                    names: vec!["podnapisi".to_owned()],
                })
                .await
        ),
        format!("{:?}", finder.fetch(item.clone()).await),
        format!("{:?}", finder.missing().await),
        format!("{:?}", finder.placed(item.clone()).await),
        format!(
            "{:?}",
            finder
                .placed(SubtitledItem {
                    which: Kind::Movies,
                    id: lemonfiber_ports::service::CuratorId::from(7),
                    episode: None,
                })
                .await
        ),
        format!("{:?}", finder.placements().await),
        format!("{:?}", finder.flag(&flag).await),
        format!("{:?}", finder.forget(item).await),
    ]
}

#[tokio::test]
async fn a_subtitle_finder_answers_and_is_told_through_its_contract_as_it_is_in_process() {
    crosses_alike!(
        script,
        fetch::Adapter,
        [
            "watch",
            "languages",
            "use_providers",
            "fetch",
            "flag",
            "forget"
        ]
    );
}
