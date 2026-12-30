//! The filters kept, each whole, with the revision a caller names it as it read it by.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::ANNOUNCE_FILTERS;
use crate::config::store::Failure;
use crate::error::Problem;
use crate::ports::service::AnnounceRule;

/// One filter as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeptRule {
    /// The filter.
    pub(crate) rule: AnnounceRule,
    /// What it is named as it stands now by, another after every change.
    pub(crate) revision: String,
    /// When it was last put back in the watcher, in whole Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) put_back: Option<u64>,
}

/// Every filter kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Filters {
    /// How many changes were ever made, which the next revision is numbered after.
    #[serde(default)]
    changes: u64,
    /// Each filter, in the order it was made.
    #[serde(default)]
    filters: Vec<KeptRule>,
}

impl Filters {
    /// Each filter kept.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &KeptRule> {
        self.filters.iter()
    }

    /// The filter kept as `id`.
    pub(crate) fn find(&self, id: &str) -> Option<&KeptRule> {
        self.filters.iter().find(|kept| kept.rule.id == id)
    }

    /// The next revision, which no filter has had.
    fn next(&mut self) -> String {
        self.changes += 1;
        self.changes.to_string()
    }

    /// Keep `current` as the filter `id`, or forget it where there is none, answering what
    /// was kept before. A filter kept as it was keeps its revision.
    pub(super) fn settle(
        &mut self,
        id: &str,
        current: Option<AnnounceRule>,
    ) -> Option<AnnounceRule> {
        let at = self.filters.iter().position(|kept| kept.rule.id == id);
        let previous = at
            .and_then(|at| self.filters.get(at))
            .map(|kept| kept.rule.clone());
        if previous == current {
            return previous;
        }
        let revision = self.next();
        match (at.and_then(|at| self.filters.get_mut(at)), current) {
            (Some(kept), Some(rule)) => {
                kept.rule = rule;
                kept.revision = revision;
            }
            (None, Some(rule)) => self.filters.push(KeptRule {
                rule,
                revision,
                put_back: None,
            }),
            (_, None) => self.filters.retain(|kept| kept.rule.id != id),
        }
        previous
    }
}

/// Every filter kept.
///
/// # Errors
///
/// Where the record is there and cannot be read.
pub(crate) fn kept(ctx: &Ctx) -> Result<Filters, Box<Problem>> {
    crate::app::record::read(crate::app::targets::beside_env(ctx, ANNOUNCE_FILTERS).as_deref())
}

/// Make `change` to the filters kept, held from the reading to the writing.
///
/// # Errors
///
/// Where there is nowhere to keep them, or they cannot be held, read or written.
pub(super) fn amended(ctx: &Ctx, change: &mut dyn FnMut(&mut Filters)) -> Result<(), Box<Problem>> {
    crate::app::record::changed(ctx, ANNOUNCE_FILTERS, change)
}

/// Put the filter `id` back to `value`, or forget it where there is none, in the record
/// beside `env_file`: only where what is kept is what the change `left`, and otherwise
/// answering the name of the filter left as it is.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(crate) fn refiltered(
    env_file: &Path,
    id: &str,
    value: Option<&AnnounceRule>,
    left: Option<&AnnounceRule>,
) -> Result<Option<String>, Failure> {
    let at = env_file.with_file_name(ANNOUNCE_FILTERS);
    let unreadable = |reason: String| Failure::Unreadable {
        path: at.clone(),
        reason,
    };
    let _hold = crate::config::held::Hold::taken(&at).map_err(|why| unreadable(why.to_string()))?;
    let mut filters: Filters = match std::fs::read_to_string(&at) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Filters::default(),
        Err(why) => return Err(unreadable(why.to_string())),
        Ok(text) => serde_json::from_str(&text).map_err(|why| unreadable(why.to_string()))?,
    };
    let now = filters.find(id).map(|kept| &kept.rule);
    if now != left {
        let name = now.or(left).map_or(id, |rule| rule.name.as_str());
        return Ok(Some(format!("the announce filter {name}")));
    }
    filters.settle(id, value.cloned());
    crate::config::store::write(&at, &serde_json::to_string(&filters).unwrap_or_default())?;
    Ok(None)
}
