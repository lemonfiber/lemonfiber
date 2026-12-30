//! Whether a run of changes to the filters can be put back, asked before any of it is.

use std::collections::BTreeMap;

use super::{checking, store};
use crate::app::Ctx;
use crate::journal::{Change, Kind};
use crate::ports::service::AnnounceRule;

/// Why a change of `run`, oldest first, cannot be put back, with what it was made to: the
/// filters are not as the run left them, or putting it back would give two one name. None
/// where every one can be.
///
/// The run is put back on a copy of what is kept, newest first, so what is asked is how it
/// would end and not how each change stands alone.
pub(crate) fn unfilterable(ctx: &Ctx, run: &[&Change]) -> Option<(String, String)> {
    let mut ours = run
        .iter()
        .rev()
        .filter_map(|change| match &change.kind {
            Kind::Filtered {
                id,
                previous,
                current,
                ..
            } => Some((&change.target, id, previous.as_deref(), current.as_deref())),
            _ => None,
        })
        .peekable();
    let target = ours.peek()?.0.clone();
    let kept = match store::kept(ctx) {
        Ok(kept) => kept,
        Err(problem) => return Some((target, problem.summary)),
    };
    let mut rules: BTreeMap<&str, &AnnounceRule> = kept
        .iter()
        .map(|kept| (kept.rule.id.as_str(), &kept.rule))
        .collect();
    for (changed, id, previous, current) in ours {
        if rules.get(id.as_str()).copied() != current {
            let why = "it is not as this change left it any more".to_owned();
            return Some((changed.clone(), why));
        }
        match previous {
            Some(rule) => rules.insert(id, rule),
            None => rules.remove(id.as_str()),
        };
    }
    let names: Vec<&str> = rules.values().map(|rule| rule.name.as_str()).collect();
    names.iter().enumerate().find_map(|(at, name)| {
        names
            .iter()
            .skip(at + 1)
            .any(|other| checking::same(name, other))
            .then(|| {
                let why = format!("it would leave two filters named {name}");
                (target.clone(), why)
            })
    })
}

#[cfg(test)]
mod tests;
