//! `subtitles.fetch`: what a subtitle finder is asked, the service that finds subtitles
//! for what the curators it watches file.
//!
//! It is told which curators to watch, each by the kind of video it files, and is read
//! back so a curator already watched is left alone. From minor `1` it is held to the
//! household's languages and the providers it may use, and asked to fetch, what it
//! placed, what is missing, to replace a placement flagged as wrong and to forget an item.
//! From minor `2` an item may name one episode of a series, and is acted on for that episode
//! alone. From minor `4` it answers everything it placed that is still as it placed it.

use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{
    ChosenProviders, CuratorId, Finding, MissingSubtitles, StandingSubtitle, SubtitleFlag,
    SubtitleFlagged, SubtitleLanguages, SubtitlePlacement, SubtitleProvider, SubtitledItem,
    Subtitles, SubtitlesFetched, Watched, Watching,
};

use super::{CURATOR, CURATOR_PORT};
use crate::conformance::Placeholder;

/// The most the answer naming everything a finder placed holds, in bytes: some sixty
/// thousand subtitles.
const PLACEMENTS_ANSWER: usize = 16 * 1024 * 1024;

/// How long a finder is given to answer everything it placed, as it looks at each file.
const PLACEMENTS_DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);

crate::contract! {
    /// `subtitles.fetch`: a subtitle finder.
    pub mod fetch = "subtitles.fetch" @ 1 holds [
        crate::Held::kept("subtitles", "Subtitles fetched and their history"),
        crate::Held::kept("languages", "Language choices made by hand"),
    ] {
        impl Subtitles {
            /// What it holds for the curator of one kind of video.
            fn watching(value which: Kind) -> Watching where asks = Asked { which: Kind::Tv };
            /// Watch a curator, and switch watching it on.
            fn watch(refer watched: &Watched as Watched) -> () where asks = Asked {
                watched: Watched {
                    which: Kind::Tv,
                    host: CURATOR.to_owned(),
                    port: CURATOR_PORT,
                    api_key: Placeholder::Minted.written(),
                },
            };
        }
        impl Finding {
            /// Seek exactly these languages in this order, answering those held before.
            fn languages(refer languages: &SubtitleLanguages as SubtitleLanguages) -> SubtitleLanguages where since = 1, asks = Asked {
                languages: SubtitleLanguages { codes: vec![LANGUAGE.to_owned()] },
            };
            /// The languages it seeks now, in order, writing nothing.
            fn held_languages() -> SubtitleLanguages where since = 1, asks = Asked {};
            /// Each provider it offers, whether it needs a paid tier or an account, and
            /// where it stands.
            fn providers() -> Vec<SubtitleProvider> where since = 1, asks = Asked {};
            /// Use these providers and switch every other off.
            fn use_providers(refer chosen: &ChosenProviders as ChosenProviders) -> () where since = 1, asks = Asked {
                chosen: ChosenProviders::default(),
            };
            /// Fetch one item's wanted languages now.
            fn fetch(value item: SubtitledItem) -> SubtitlesFetched where since = 1, asks = Asked { item: no_item() };
            /// Each tracked item lacking a wanted language.
            fn missing() -> Vec<MissingSubtitles> where since = 1, asks = Asked {};
            /// What it placed for one item.
            fn placed(value item: SubtitledItem) -> Vec<SubtitlePlacement> where since = 1, asks = Asked { item: no_item() };
            /// Everything it placed that is still as it placed it.
            fn placements() -> Vec<StandingSubtitle> where since = 4, largest = PLACEMENTS_ANSWER, deadline = PLACEMENTS_DEADLINE, asks = Asked {};
            /// Remove a placement flagged as wrong, keep it from being placed again and
            /// fetch its language again.
            fn flag(refer flag: &SubtitleFlag as SubtitleFlag) -> SubtitleFlagged where since = 1, asks = Asked {
                flag: SubtitleFlag {
                    item: no_item(),
                    placement: SubtitlePlacement {
                        language: LANGUAGE.to_owned(),
                        provider: NO_PROVIDER.to_owned(),
                        file: NO_FILE.to_owned(),
                    },
                },
            };
            /// Remove every subtitle placed for one item.
            fn forget(value item: SubtitledItem) -> () where since = 1, asks = Asked { item: no_item() };
        }
    }
}

/// The language every case that names one asks for.
const LANGUAGE: &str = "en";

/// An item no finder tracks, as every case naming one asks for it.
fn no_item() -> SubtitledItem {
    SubtitledItem {
        which: Kind::Tv,
        id: CuratorId::from(0),
        episode: None,
    }
}

/// A provider no finder offers.
const NO_PROVIDER: &str = "no-such-provider";

/// A file no finder placed.
const NO_FILE: &str = "/no/such/subtitle.srt";
