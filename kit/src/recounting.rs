//! What happened on a server of the family as one history: a film or episode added to a
//! library, read from its items newest first, and a problem it raised about itself, read
//! from its activity log, told in the order they happened.

use lemonfiber_adapter_kit::recounting::Entry;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{Event, Failure, Happened};
use lemonfiber_ports::Instant;
use serde::Deserialize;

use crate::client::{item_type, Dialect, Server};
use crate::item::EPISODE;

/// How many items or entries are read at a time.
const PAGE: usize = 100;

/// What a server says in words of its own about its activity log.
pub trait Recounted: Dialect {
    /// The path of `most` activity entries from the `start`th, newest first.
    fn entries(start: usize, most: usize) -> String;

    /// Whether `activity` is a problem the server raised about itself, and so told.
    fn told(activity: &Activity) -> bool;
}

/// One entry of a server's activity log.
#[derive(Deserialize)]
pub struct Activity {
    #[serde(rename = "Id")]
    id: u64,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "ShortOverview", default)]
    overview: Option<String>,
    #[serde(rename = "Date", default)]
    date: String,
    /// How severe the server filed it as.
    #[serde(rename = "Severity", default)]
    pub severity: String,
    /// The account it names, where it names one.
    #[serde(rename = "UserId", default)]
    pub user: Option<String>,
    /// The type the server filed it under.
    #[serde(rename = "Type", default)]
    pub kind: String,
}

impl Activity {
    /// The entry's own number in the server's log.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// When it was written, where it names a moment.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        Instant::from_service_text(&self.date).filter(|at| at.seconds() > 0)
    }

    fn event<D: Recounted>(&self) -> Option<Event> {
        D::told(self).then(|| Event {
            event: Happened::Health,
            reference: None,
            name: self.name.clone(),
            reason: self
                .overview
                .clone()
                .filter(|overview| !overview.is_empty()),
            cleared: false,
        })
    }
}

/// The cursor: the newest item told by its added time and id, and the newest activity
/// entry told by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cursor {
    added: Added,
    entry: u64,
}

/// An item's added time, written so two compare as text in the order they happened, and
/// its id.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Added {
    at: String,
    id: String,
}

impl Cursor {
    fn written(&self) -> String {
        format!("{}|{}|{}", self.added.at, self.added.id, self.entry)
    }

    fn read(cursor: &str) -> Option<Self> {
        let mut parts = cursor.split('|');
        let (at, id, entry) = (parts.next()?, parts.next()?, parts.next()?);
        parts.next().is_none().then_some(())?;
        Some(Self {
            added: Added {
                at: at.to_owned(),
                id: id.to_owned(),
            },
            entry: entry.parse().ok()?,
        })
    }
}

#[derive(Deserialize)]
struct Page<T> {
    #[serde(rename = "Items", default = "Vec::new")]
    items: Vec<T>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "Id")]
    id: String,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "SeriesName", default)]
    series: Option<String>,
    #[serde(rename = "DateCreated", default)]
    created: String,
}

impl Item {
    fn added(&self) -> Added {
        Added {
            at: comparable(&self.created),
            id: self.id.clone(),
        }
    }

    fn event(&self) -> Event {
        let name = match &self.series {
            Some(series) if !series.is_empty() => format!("{series}: {}", self.name),
            _ => self.name.clone(),
        };
        Event {
            event: Happened::Added,
            reference: Some(self.id.clone()),
            name,
            reason: None,
            cleared: false,
        }
    }
}

/// One happening read from the server, before it is told.
enum Happening {
    Added(Item),
    Raised(Activity),
}

/// An instant as a server writes it, its fraction of a second written to seven digits,
/// so two compare as text in the order they happened.
fn comparable(instant: &str) -> String {
    let instant = instant.trim_end_matches('Z');
    let (whole, fraction) = instant.split_once('.').unwrap_or((instant, ""));
    format!("{whole}.{fraction:0<7}Z")
}

async fn items_page<D: Dialect>(
    server: &Server<D>,
    start: usize,
    most: usize,
) -> Result<Vec<Item>, Failure> {
    let path = format!(
        "/Items?Recursive=true&IncludeItemTypes={},{EPISODE}&SortBy=DateCreated&SortOrder=Descending&Fields=DateCreated&StartIndex={start}&Limit={most}",
        item_type(Kind::Movies)
    );
    read_page(server, &path, "a list of items").await
}

async fn entries_page<D: Recounted>(
    server: &Server<D>,
    start: usize,
    most: usize,
) -> Result<Vec<Activity>, Failure> {
    read_page(server, &D::entries(start, most), "its activity log").await
}

pub(crate) async fn read_page<D: Dialect, T: serde::de::DeserializeOwned>(
    server: &Server<D>,
    path: &str,
    what: &str,
) -> Result<Vec<T>, Failure> {
    let response = server.as_admin(Method::Get, path, None).await?;
    server
        .endpoint()
        .decode::<Page<T>>(&response, what)
        .map(|page| page.items)
}

async fn items_after<D: Recounted>(
    server: &Server<D>,
    after: &Added,
) -> Result<Vec<Item>, Failure> {
    let mut newer = Vec::new();
    loop {
        let page = items_page(server, newer.len(), PAGE).await?;
        let read = page.len();
        let before = newer.len();
        newer.extend(page.into_iter().take_while(|item| item.added() > *after));
        if read < PAGE || newer.len() - before < read {
            break;
        }
    }
    newer.reverse();
    Ok(newer)
}

async fn entries_after<D: Recounted>(
    server: &Server<D>,
    after: u64,
) -> Result<Vec<Activity>, Failure> {
    let mut newer = Vec::new();
    loop {
        let page = entries_page(server, newer.len(), PAGE).await?;
        let read = page.len();
        let before = newer.len();
        newer.extend(page.into_iter().take_while(|entry| entry.id > after));
        if read < PAGE || newer.len() - before < read {
            break;
        }
    }
    newer.reverse();
    Ok(newer)
}

async fn newest_entry<D: Recounted>(server: &Server<D>) -> Result<u64, Failure> {
    Ok(entries_page(server, 0, 1)
        .await?
        .first()
        .map_or(0, |entry| entry.id))
}

/// The cursor naming everything `server` holds now: its newest item and activity entry.
///
/// # Errors
///
/// Where the server cannot be asked or its answer read.
pub async fn newest<D: Recounted>(server: &Server<D>) -> Result<String, Failure> {
    let added = items_page(server, 0, 1)
        .await?
        .first()
        .map(Item::added)
        .unwrap_or_default();
    let entry = newest_entry(server).await?;
    Ok(Cursor { added, entry }.written())
}

/// What happened on `server` after `cursor`, oldest first, each with the cursor naming
/// it; none where the cursor is not one this kit wrote or names an entry the server no
/// longer holds.
///
/// # Errors
///
/// Where the server cannot be asked or its answer read.
pub async fn after<D: Recounted>(
    server: &Server<D>,
    cursor: &str,
) -> Result<Option<Vec<Entry>>, Failure> {
    let Some(mut cursor) = Cursor::read(cursor) else {
        return Ok(None);
    };
    if newest_entry(server).await? < cursor.entry {
        return Ok(None);
    }
    let items = items_after(server, &cursor.added).await?;
    let entries = entries_after(server, cursor.entry).await?;
    let mut happened: Vec<(String, Happening)> = items
        .into_iter()
        .map(|item| (item.added().at, Happening::Added(item)))
        .chain(
            entries
                .into_iter()
                .map(|entry| (comparable(&entry.date), Happening::Raised(entry))),
        )
        .collect();
    happened.sort_by(|one, other| one.0.cmp(&other.0));
    Ok(Some(
        happened
            .into_iter()
            .map(|(_, happening)| {
                let event = match happening {
                    Happening::Added(item) => {
                        cursor.added = item.added();
                        Some(item.event())
                    }
                    Happening::Raised(entry) => {
                        cursor.entry = entry.id;
                        entry.event::<D>()
                    }
                };
                Entry {
                    position: cursor.written(),
                    event,
                }
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests;
