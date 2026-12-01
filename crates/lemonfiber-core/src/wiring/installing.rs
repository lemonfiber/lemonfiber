//! What installing a plugin would change in the wiring, stated before it happens.

use crate::origin::Origin;
use crate::plugin::Installed;
use lemonfiber_manifest::Manifest;

use super::{settle, Chosen, Contest, Reaches, Settled, Wired};

/// Every ask `adding`'s services would make once it is installed beside `installed`, as
/// each would then stand.
#[must_use]
pub fn asked_by(
    manifest: &Manifest,
    installed: &[Installed],
    adding: &Installed,
    chosen: &Chosen,
) -> Vec<Wired> {
    let mut after = installed.to_vec();
    after.push(adding.clone());
    settle(manifest, &after, chosen)
        .into_iter()
        .filter(
            |wired| matches!(&wired.origin, Origin::Plugin { named } if *named == adding.plugin),
        )
        .collect()
}

/// Every ask that installing `adding` would leave contested and that is not contested
/// now, answered as it would then stand.
///
/// The change an install makes to the wiring, which is a change like any other and is
/// stated before it happens: an ask one service answered becomes an ask nothing answers
/// until somebody chooses, and an operator finding that out from a service that stopped
/// reaching its library would have been told nothing by a rehearsal that said
/// everything else.
#[must_use]
pub fn contested_by(
    manifest: &Manifest,
    installed: &[Installed],
    adding: &Installed,
    chosen: &Chosen,
) -> Vec<Contest> {
    let already = contests(&settle(manifest, installed, chosen));
    let mut after = installed.to_vec();
    after.push(adding.clone());
    contests(&settle(manifest, &after, chosen))
        .into_iter()
        .filter(|one| {
            !already
                .iter()
                .any(|was| was.by == one.by && was.capability == one.capability)
        })
        .collect()
}

/// Every link that stands contested, as the contest it is.
fn contests(wired: &[Wired]) -> Vec<Contest> {
    wired
        .iter()
        .filter_map(|one| match &one.reaches {
            Reaches::Asked {
                capability,
                settled: Settled::Contested { claimants },
                ..
            } => Some(Contest {
                by: one.by.clone(),
                capability: capability.clone(),
                claimants: claimants.clone(),
            }),
            _ => None,
        })
        .collect()
}
