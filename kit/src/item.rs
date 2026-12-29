//! An item as a server of the family lists it, read as the item the contracts name.

use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{EpisodeNumbers, Holds, Item, Medium};

use crate::client::item_type;

/// The item type a server files an episode under.
pub const EPISODE: &str = "Episode";

/// One item as a server lists it.
#[derive(serde::Deserialize)]
pub struct ItemResource {
    /// The server's id for it.
    #[serde(rename = "Id", default)]
    pub id: String,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "ProductionYear", default)]
    year: Option<u16>,
    #[serde(rename = "Type", default)]
    medium: String,
    #[serde(rename = "ImageTags", default)]
    images: Images,
    #[serde(rename = "BackdropImageTags", default)]
    backdrops: Vec<String>,
    #[serde(rename = "IsFolder", default)]
    folder: bool,
    #[serde(rename = "ProviderIds", default)]
    providers: Providers,
    /// The series an episode belongs to.
    #[serde(rename = "SeriesId", default)]
    pub series: Option<String>,
    #[serde(rename = "ParentIndexNumber", default)]
    season: Option<u32>,
    /// Its number among its season's episodes, or a season's among its series'.
    #[serde(rename = "IndexNumber", default)]
    pub number: Option<u32>,
}

#[derive(serde::Deserialize, Default)]
struct Providers {
    #[serde(rename = "Tmdb", default)]
    tmdb: Option<String>,
    #[serde(rename = "Tvdb", default)]
    tvdb: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct Images {
    #[serde(rename = "Primary", default)]
    primary: Option<String>,
}

/// A page of items as a server lists them.
#[derive(serde::Deserialize)]
pub struct ItemsResource {
    /// The items on it.
    #[serde(rename = "Items", default)]
    pub items: Vec<ItemResource>,
}

impl ItemResource {
    /// The item as the contracts name it.
    #[must_use]
    pub fn item(self) -> Item {
        let medium = medium(&self.medium);
        Item {
            holds: self.holds(),
            reference: self.reference(medium),
            episode: self.numbers(medium),
            id: self.id,
            title: self.name,
            year: self.year,
            medium,
        }
    }

    fn reference(&self, medium: Medium) -> Option<i64> {
        let named = match medium {
            Medium::Film => self.providers.tmdb.as_deref(),
            Medium::Series => self.providers.tvdb.as_deref(),
            Medium::Episode | Medium::Other => None,
        };
        reference(named)
    }

    /// A series' reference in the catalogue it is filed by, where it is a series and
    /// carries one.
    #[must_use]
    pub fn series_reference(&self) -> Option<i64> {
        self.is_a_series()
            .then(|| reference(self.providers.tvdb.as_deref()))
            .flatten()
    }

    fn numbers(&self, medium: Medium) -> Option<EpisodeNumbers> {
        match (medium, self.season, self.number) {
            (Medium::Episode, Some(season), Some(number)) => {
                Some(EpisodeNumbers { season, number })
            }
            _ => None,
        }
    }

    /// Which pictures it holds, and whether it plays itself.
    #[must_use]
    pub fn holds(&self) -> Holds {
        Holds {
            poster: self.images.primary.is_some(),
            backdrop: !self.backdrops.is_empty(),
            plays: !self.folder,
        }
    }

    /// Whether it is a series.
    #[must_use]
    pub fn is_a_series(&self) -> bool {
        self.medium == item_type(Kind::Tv)
    }

    /// Whether it is an episode.
    #[must_use]
    pub fn is_an_episode(&self) -> bool {
        self.medium == EPISODE
    }
}

fn reference(named: Option<&str>) -> Option<i64> {
    named
        .and_then(|named| named.parse::<i64>().ok())
        .filter(|reference| *reference > 0)
}

fn medium(word: &str) -> Medium {
    if word == item_type(Kind::Movies) {
        Medium::Film
    } else if word == item_type(Kind::Tv) {
        Medium::Series
    } else if word == EPISODE {
        Medium::Episode
    } else {
        Medium::Other
    }
}

#[cfg(test)]
mod tests;
