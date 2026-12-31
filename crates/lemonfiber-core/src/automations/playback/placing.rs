//! Which film or series a play is of, asked of the media server while it plays, so that what is
//! kept never rests on an id another server, or the same one rebuilt, gives to something else.

use std::collections::BTreeMap;

use futures_util::stream::{self, StreamExt};
use lemonfiber_contract::capabilities::media::serve;

use crate::ports::service::{Item, Medium, PlayedItem};

/// How many items the media server is asked of at once.
const AT_ONCE: usize = 8;

/// The catalogue reference of the film, or of the series an episode is of, by the media
/// server's id of what was played.
pub(super) type Placed = BTreeMap<String, i64>;

/// The reference of each film and episode of `items` that `server` holds as it was played.
pub(super) async fn placed(server: &dyn serve::Fills, items: Vec<&PlayedItem>) -> Placed {
    let distinct: BTreeMap<&str, &PlayedItem> = items
        .into_iter()
        .filter(|item| matches!(item.medium, Medium::Film | Medium::Episode))
        .map(|item| (item.id.as_str(), item))
        .collect();
    let distinct: Vec<PlayedItem> = distinct.into_values().cloned().collect();
    stream::iter(distinct)
        .map(|item| async move {
            let held = server.title(None, &item.id).await.ok().flatten()?.item;
            let reference = held.reference.filter(|_| is(&item, &held))?;
            Some((item.id, reference))
        })
        .buffer_unordered(AT_ONCE)
        .filter_map(std::future::ready)
        .collect()
        .await
}

/// Whether `held` is what was played as `item`.
fn is(item: &PlayedItem, held: &Item) -> bool {
    item.medium == held.medium
        && item.episode == held.episode
        && called(&item.title) == called(&held.title)
}

/// `name` as it is held against another: its letters and digits, without what stands in
/// brackets at its end.
pub(crate) fn called(name: &str) -> String {
    let name = name.trim();
    let bare = name
        .strip_suffix(')')
        .and_then(|inner| inner.rfind('(').and_then(|at| inner.get(..at)))
        .unwrap_or(name);
    let letters = |said: &str| -> String {
        let kept = said.chars().filter(|one| one.is_alphanumeric());
        kept.flat_map(char::to_lowercase).collect()
    };
    let bare = letters(bare);
    if bare.is_empty() {
        letters(name)
    } else {
        bare
    }
}
