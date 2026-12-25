//! What an update that holds carries of who holds a part: the record that lemonfiber
//! holds it, moved to the new install where the part keeps where its data lives and the
//! adapter that claims it.

use lemonfiber_contract::capabilities::owner::claim;

use super::recording::{ours, record_ours};
use super::Ctx;
use crate::plugin::Installed;

/// Each service of `installed` that answers `owner.claim` at its major for the part `id`.
fn claimers<'a>(installed: &'a Installed, id: &str) -> Vec<&'a str> {
    installed
        .services
        .iter()
        .filter(|placed| placed.answers(claim::CAPABILITY, claim::MAJOR))
        .filter(|placed| {
            installed
                .upstream_of(placed)
                .is_some_and(|part| part.service == id)
        })
        .map(|placed| placed.service.as_str())
        .collect()
}

/// Where the part `id` of `installed` keeps its data: its configuration directory, whether
/// it takes the data directory, and each further mount.
fn data<'a>(
    installed: &'a Installed,
    id: &str,
) -> Option<(&'a str, bool, &'a [lemonfiber_manifest::container::Mount])> {
    let placed = installed
        .services
        .iter()
        .find(|placed| placed.service == id)?;
    Some((
        placed.config_path.as_str(),
        placed.takes_data,
        placed.fields.mount.as_slice(),
    ))
}

/// Whether the part `id` keeps where its data lives and the adapters that claim it from
/// `was` to `would`.
pub(super) fn unchanged(was: &Installed, would: &Installed, id: &str) -> bool {
    data(was, id).is_some_and(|before| data(would, id) == Some(before))
        && claimers(was, id) == claimers(would, id)
}

/// Record, in the baseline, each of `claimed` that is still recorded lemonfiber's under
/// `was`'s install and that `would` keeps unchanged as lemonfiber's under `would`'s
/// install, where the baseline reads.
pub(crate) fn carried(ctx: &Ctx, (was, would): (&Installed, &Installed), claimed: &[String]) {
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let carrying: Vec<&str> = claimed
        .iter()
        .map(String::as_str)
        .filter(|id| ours(&baseline, id, was.installed_at) && unchanged(was, would, id))
        .collect();
    if lost || carrying.is_empty() {
        return;
    }
    let at = ctx.stamp();
    for id in carrying {
        record_ours(&mut baseline, (id, would.installed_at), at);
    }
    super::super::save_baseline(ctx, &baseline);
}

#[cfg(test)]
mod tests;
