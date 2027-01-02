//! The upstream as a subtitle finder, and a finder watching nothing.

use async_trait::async_trait;
use lemonfiber_ports::Instant;
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{
    ChosenProviders, Failure, Finding, MissingSubtitles, StandingSubtitle, SubtitleFlag,
    SubtitleFlagged, SubtitleLanguages, SubtitlePlacement, SubtitleProvider, SubtitleProviderState,
    SubtitledItem, Subtitles, SubtitlesFetched, UnfoundSubtitle, Watched, Watching,
};

use super::Upstream;

#[async_trait]
impl Subtitles for Upstream {
    async fn watching(&self, which: Kind) -> Result<Watching, Failure> {
        Ok(Watching {
            enabled: which == Kind::Tv,
            host: which.media_type().to_owned(),
            port: 8989,
            keyed: true,
        })
    }
    async fn watch(&self, watched: &Watched) -> Result<(), Failure> {
        self.tell(format!("watch {watched:?}"));
        Ok(())
    }
}

#[async_trait]
impl Finding for Upstream {
    async fn languages(&self, languages: &SubtitleLanguages) -> Result<SubtitleLanguages, Failure> {
        self.tell(format!("languages {languages:?}"));
        Ok(SubtitleLanguages {
            codes: vec![HELD_LANGUAGE.to_owned()],
        })
    }
    async fn held_languages(&self) -> Result<SubtitleLanguages, Failure> {
        Ok(SubtitleLanguages {
            codes: vec![HELD_LANGUAGE.to_owned()],
        })
    }
    async fn providers(&self) -> Result<Vec<SubtitleProvider>, Failure> {
        Ok(providers())
    }
    async fn use_providers(&self, chosen: &ChosenProviders) -> Result<(), Failure> {
        self.tell(format!("use_providers {chosen:?}"));
        Ok(())
    }
    async fn fetch(&self, item: SubtitledItem) -> Result<SubtitlesFetched, Failure> {
        self.tell(format!("fetch {item:?}"));
        Ok(SubtitlesFetched {
            placed: vec![placement()],
            unfound: vec![UnfoundSubtitle {
                language: UNFOUND_LANGUAGE.to_owned(),
                why: "no provider had one".to_owned(),
            }],
        })
    }
    async fn missing(&self) -> Result<Vec<MissingSubtitles>, Failure> {
        Ok(vec![MissingSubtitles {
            item: SubtitledItem {
                which: Kind::Movies,
                id: lemonfiber_ports::service::CuratorId::integer(7),
                episode: None,
            },
            languages: vec![UNFOUND_LANGUAGE.to_owned()],
        }])
    }
    async fn placed(&self, item: SubtitledItem) -> Result<Vec<SubtitlePlacement>, Failure> {
        Ok(placed(&item))
    }
    async fn placements(&self) -> Result<Vec<StandingSubtitle>, Failure> {
        Ok(vec![StandingSubtitle {
            item: SubtitledItem {
                which: Kind::Tv,
                id: lemonfiber_ports::service::CuratorId::integer(1),
                episode: None,
            },
            placement: placement(),
            at: Instant::from_seconds(1_796_200_000),
        }])
    }
    async fn flag(&self, flag: &SubtitleFlag) -> Result<SubtitleFlagged, Failure> {
        self.tell(format!("flag {flag:?}"));
        Ok(SubtitleFlagged::Replaced {
            placement: SubtitlePlacement {
                provider: FREE_PROVIDER.to_owned(),
                ..placement()
            },
        })
    }
    async fn forget(&self, item: SubtitledItem) -> Result<(), Failure> {
        self.tell(format!("forget {item:?}"));
        Ok(())
    }
}

/// What the upstream placed for `item`: one subtitle for an item of television, nothing
/// for anything else.
fn placed(item: &SubtitledItem) -> Vec<SubtitlePlacement> {
    if item.which == Kind::Tv {
        vec![placement()]
    } else {
        Vec::new()
    }
}

/// The language the upstream held before it was told its languages.
pub const HELD_LANGUAGE: &str = "nl";

/// A language the upstream finds no subtitle in.
pub const UNFOUND_LANGUAGE: &str = "fr";

/// The provider the upstream offers needing neither a paid tier nor an account.
pub const FREE_PROVIDER: &str = "podnapisi";

/// The provider the upstream offers needing an account.
pub const ACCOUNT_PROVIDER: &str = "opensubtitlescom";

/// The provider the upstream offers needing a paid tier.
pub const PAID_PROVIDER: &str = "subscene-plus";

/// Each provider the upstream offers: one free, one needing an account and one needing
/// a paid tier, all working, and one refusing and one rate limited, both free.
#[must_use]
pub fn providers() -> Vec<SubtitleProvider> {
    let free = |name: &str, state: SubtitleProviderState| SubtitleProvider {
        name: name.to_owned(),
        paid: false,
        account: false,
        state,
    };
    vec![
        free(FREE_PROVIDER, SubtitleProviderState::Working),
        SubtitleProvider {
            account: true,
            ..free(ACCOUNT_PROVIDER, SubtitleProviderState::Working)
        },
        SubtitleProvider {
            paid: true,
            ..free(PAID_PROVIDER, SubtitleProviderState::Working)
        },
        free(
            "addic7ed",
            SubtitleProviderState::Refused {
                why: "the credential is not taken".to_owned(),
            },
        ),
        free(
            "yifysubtitles",
            SubtitleProviderState::RateLimited {
                until: Instant::from_seconds(1_796_300_000),
            },
        ),
    ]
}

/// The subtitle the upstream placed for the item of television.
fn placement() -> SubtitlePlacement {
    SubtitlePlacement {
        language: "en".to_owned(),
        provider: ACCOUNT_PROVIDER.to_owned(),
        file: "/data/media/tv/Show/Season 01/Show - S01E01.en.srt".to_owned(),
    }
}

/// A subtitle finder watching nothing.
pub struct WatchingNothing;

#[async_trait]
impl Subtitles for WatchingNothing {
    async fn watching(&self, _which: Kind) -> Result<Watching, Failure> {
        Ok(Watching {
            enabled: false,
            host: String::new(),
            port: 0,
            keyed: false,
        })
    }
    async fn watch(&self, _watched: &Watched) -> Result<(), Failure> {
        Ok(())
    }
}

#[async_trait]
impl Finding for WatchingNothing {
    async fn languages(
        &self,
        _languages: &SubtitleLanguages,
    ) -> Result<SubtitleLanguages, Failure> {
        Ok(SubtitleLanguages::default())
    }
    async fn held_languages(&self) -> Result<SubtitleLanguages, Failure> {
        Ok(SubtitleLanguages::default())
    }
    async fn providers(&self) -> Result<Vec<SubtitleProvider>, Failure> {
        Ok(Vec::new())
    }
    async fn use_providers(&self, _chosen: &ChosenProviders) -> Result<(), Failure> {
        Ok(())
    }
    async fn fetch(&self, _item: SubtitledItem) -> Result<SubtitlesFetched, Failure> {
        Ok(SubtitlesFetched::default())
    }
    async fn missing(&self) -> Result<Vec<MissingSubtitles>, Failure> {
        Ok(Vec::new())
    }
    async fn placed(&self, _item: SubtitledItem) -> Result<Vec<SubtitlePlacement>, Failure> {
        Ok(Vec::new())
    }
    async fn placements(&self) -> Result<Vec<StandingSubtitle>, Failure> {
        Ok(Vec::new())
    }
    async fn flag(&self, _flag: &SubtitleFlag) -> Result<SubtitleFlagged, Failure> {
        Ok(SubtitleFlagged::Unreplaced {
            why: NOTHING_PLACED.to_owned(),
        })
    }
    async fn forget(&self, _item: SubtitledItem) -> Result<(), Failure> {
        Ok(())
    }
}

/// Why a finder watching nothing replaces no placement.
pub const NOTHING_PLACED: &str = "nothing was placed";
