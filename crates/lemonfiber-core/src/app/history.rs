//! Reading back everything lemonfiber changed, and whether each could be put back.
//!
//! The record exists already — every apply, seed and reconfigure journals what it did,
//! with the values on both sides. What this adds is a way to *look* at it, and the
//! judgement [`crate::rollback`] makes about each entry, so an operator can see what
//! happened and what could be undone before asking for anything to be.
//!
//! Reading only. Nothing here puts a change back.

use crate::config::store::is_secret;
use crate::journal::{horizon, Change, Kind};
use crate::model::{ChangeReport, HistoryReport};
use crate::rollback::{standing, together};

use super::Ctx;

/// Everything lemonfiber changed, newest first.
///
/// A machine with nowhere to keep a journal has recorded no changes, which is an empty
/// history rather than a refusal.
///
/// # Errors
///
/// Where the journal is there and cannot be read. An empty history in its place would
/// tell an operator nothing had changed on a machine whose record of what changed is
/// the thing that is broken.
pub fn history(ctx: &Ctx) -> Result<HistoryReport, Box<crate::error::Problem>> {
    let Some(paths) = super::targets::layout(ctx) else {
        return Ok(HistoryReport {
            horizon: horizon(&[]),
            ..HistoryReport::default()
        });
    };
    let journal = super::recover::journal_at(&paths.journal())
        .map_err(|failure| Box::new(crate::error::Diagnose::problem(&failure)))?;
    let changes = &crate::automations::with_owed(ctx, journal.changes());

    // What the environment file holds now, for the drift question. Read once: asking per
    // change would read the same file as many times as there are entries.
    let holds = crate::settings::holding(ctx);

    // And what a file holds, for a region: whether it is still the one written.
    let reads = |path: &str| -> Option<String> { std::fs::read_to_string(path).ok() };

    let withdrawn = crate::collected::run::withdrawn(ctx);

    let mut read: Vec<ChangeReport> = changes
        .iter()
        .enumerate()
        .map(|(at, change)| {
            let later = changes.get(at + 1..).unwrap_or_default();
            told(
                change,
                super::recover::unseedable(ctx, changes, change)
                    .unwrap_or_else(|| standing(change, later, &holds, &reads)),
                together(changes, &change.operation, change.at).len(),
                &withdrawn,
            )
        })
        .collect();
    read.reverse();

    Ok(HistoryReport {
        changes: read,
        horizon: horizon(changes),
    })
}

/// One change, as an operator reads it.
///
/// A secret says what changed and never what to. The rest of this product refuses to
/// write a credential down a second time; a read that printed one would be the same
/// leak arriving by a different route, and this is the output an operator pastes into
/// a forum thread when they are asking why something broke.
///
/// That it *had* a value before is still said, because that is what separates a
/// setting being given one from a setting being changed, and neither is the value.
///
/// `withdrawn` names each ask already taken back, whose undoing deletes nothing more.
fn told(
    change: &Change,
    standing: crate::rollback::Standing,
    alongside: usize,
    withdrawn: &[String],
) -> ChangeReport {
    let (because, instead) = standing
        .refusal
        .map_or((None, None), |why| (Some(why.because), why.instead));

    ChangeReport {
        at: change.at,
        operation: change.operation.clone(),
        target: change.target.clone(),
        did: did(&change.kind),
        reversal: standing.reversal,
        because,
        instead,
        alongside,
        deletes_files: matches!(&change.kind, Kind::Asked { whole: true, kept, .. }
            if !withdrawn.contains(kept)),
        deleted: match &change.kind {
            Kind::Deleted { files } => Some((**files).clone()),
            _ => None,
        },
    }
}

/// A cleared setting, with the default the journal kept for it at the act where it kept one.
fn cleared(name: &str, default: Option<&crate::model::SettingDefault>) -> String {
    let Some(default) = default else {
        return format!("cleared {name}");
    };
    match default.said() {
        Some(said) => format!("cleared {name}, so its default, {said}, was written again"),
        None if *default == crate::model::SettingDefault::Nothing => {
            format!("cleared {name}, and nothing declared a default, so nothing was written")
        }
        None => format!("cleared {name}, so its readers' defaults were written again"),
    }
}

/// What a change did, in the operator's terms rather than the journal's.
fn did(kind: &Kind) -> String {
    match kind {
        Kind::Created { resource, .. } => format!("added a {resource}"),
        Kind::Set { key, previous, .. } if is_secret(key) => previous.as_ref().map_or_else(
            || format!("set {key}"),
            |_| format!("changed {key}, and it had a value before"),
        ),
        Kind::Set {
            key,
            previous,
            current,
        } => previous.as_ref().map_or_else(
            || format!("set {key} to {current}"),
            |was| format!("changed {key} from {was} to {current}"),
        ),
        Kind::Made { path } => format!("made {path}"),
        Kind::Moved { from, to } => format!("moved {from} to {to}"),
        Kind::Renamed { from, to } => format!("moved the setting {from} to {to}"),
        Kind::Copied { volume, to } => format!("copied the volume {volume} to {to}"),
        Kind::Region { owner, path, .. } => format!("wrote {owner}'s region into {path}"),
        Kind::Rewritten { path, .. } => format!("wrote over {path}"),
        Kind::Seeded {
            path,
            plugin,
            secret,
            ..
        } => format!("wrote the new value of {plugin}'s secret {secret} into {path}"),
        Kind::Pinned {
            previous, current, ..
        } => format!("moved from {previous} to {current}"),
        Kind::Configured { field, .. } => format!("set {field} on the service"),
        Kind::KeyMinted { name, scope } => format!("minted the key {name}, with the scope {scope}"),
        Kind::KeyCollected { name, scope } => {
            format!("handed over the key {name}, with the scope {scope}, to what collected it")
        }
        Kind::KeyRevoked { name, scope } => {
            format!("revoked the key {name}, with the scope {scope}")
        }
        Kind::DeviceKeyRegistered { name, backing } => {
            format!("registered the device key {name}, held in {backing}")
        }
        Kind::DeviceKeyRevoked { name } => format!("revoked the device key {name}"),
        Kind::PushEndpointRegistered { name } => format!("registered the push endpoint {name}"),
        Kind::PushEndpointRemoved { name } => format!("removed the push endpoint {name}"),
        Kind::DeviceApproved { member } => format!("let {member}'s device in by its code"),
        Kind::DeviceKeyMetadataImported { serial } => {
            format!("imported authenticator metadata numbered {serial}")
        }
        Kind::Setting {
            name,
            current: Some(current),
            ..
        } => format!("set {name} to {current}"),
        Kind::Setting { name, default, .. } => cleared(name, default.as_ref()),
        Kind::Secret {
            name,
            previous,
            current,
            ..
        } => secret(name, previous.is_some(), current.is_some()),
        Kind::Granted {
            plugin,
            grant,
            given,
        } => granted(plugin, &grant.credential, *given),
        Kind::Overlaid { path, current, .. } => overlaid(path, current.is_some()),
        Kind::Certified { service, .. } => {
            format!("replaced the internal certificate of {service}")
        }
        Kind::Repinned { .. } => format!("replaced {}", crate::companion::PINNED),
        Kind::Ran { service, running } => {
            format!("{} {service}", if *running { "started" } else { "stopped" })
        }
        Kind::Restarted { service } => format!("restarted {service}"),
        Kind::RoutedOut { service, .. } => format!("handed {service} its way out of the machine"),
        Kind::MovedInPlace { service, release } => {
            format!("moved {service} onto its plugin as {release} ships it, for good")
        }
        Kind::QualitySynced {
            curator,
            diff,
            unread,
        } => synced(curator, diff, unread.as_ref()),
        Kind::Filtered {
            previous, current, ..
        } => filtered(previous.as_deref(), current.as_deref()),
        Kind::Cleaned { path, .. } => format!("cleaned {path} out of the library"),
        Kind::Unqueued { kind, title, .. } => format!(
            "dropped a stuck download of {} title {title} and searched for it again",
            kind.media_type()
        ),
        Kind::Asked {
            unit,
            reference,
            kept,
            whole,
        } => asked(*unit, reference, kept, *whole),
        Kind::Deleted { files } => files.outcome(),
    }
}

/// The grant of `credential` to `plugin`, `given` or ended.
fn granted(plugin: &str, credential: &str, given: bool) -> String {
    if given {
        format!("granted {credential} to {plugin}")
    } else {
        format!("ended {plugin}'s grant of {credential}")
    }
}

/// The overlay at `path` seen changed where one is there `now`, and taken away otherwise.
fn overlaid(path: &str, now: bool) -> String {
    if now {
        format!("saw the overlay {path} change")
    } else {
        format!("saw the overlay {path} taken away")
    }
}

/// An announce filter made where none was kept `before`, removed where none is `now`, and
/// changed otherwise.
fn filtered(
    before: Option<&crate::ports::service::AnnounceRule>,
    now: Option<&crate::ports::service::AnnounceRule>,
) -> String {
    match (before, now) {
        (None, Some(now)) => format!("made the announce filter {}", now.name),
        (Some(before), None) => format!("removed the announce filter {}", before.name),
        (_, now) => format!(
            "changed the announce filter {}",
            now.map_or("", |now| now.name.as_str())
        ),
    }
}

/// The secret `name` forgotten where it holds nothing `now`, kept where it held nothing
/// `before`, and replaced otherwise.
fn secret(name: &str, before: bool, now: bool) -> String {
    match (before, now) {
        (_, false) => format!("forgot the secret {name}"),
        (false, true) => format!("kept the secret {name}"),
        (true, true) => format!("replaced the secret {name}"),
    }
}

/// An ask sent to a curator for the `unit` it holds as `reference`, kept as `kept`;
/// `whole` where the house held none of it before.
fn asked(unit: crate::collected::Unit, reference: &str, kept: &str, whole: bool) -> String {
    let rest = if whole {
        ", which undoing removes from its curator, asking it to delete every file held for it"
    } else {
        ", the rest of what the house held in part, which undoing leaves as it is"
    };
    format!(
        "asked for the {} {reference}, kept as {kept}{rest}",
        unit.noun()
    )
}

/// What a quality sync of `curator` recorded, counted, or the preset it was handed with no
/// diff and why, where it was `unread`.
fn synced(
    curator: &str,
    diff: &crate::model::SyncDiff,
    unread: Option<&crate::journal::Unread>,
) -> String {
    if let Some(unread) = unread {
        return format!(
            "handed the quality sync the preset {} for {curator}, with no diff: the catalogue \
             could not be read: {}",
            unread.preset, unread.why
        );
    }
    format!(
        "synced {curator}'s custom formats: {} created, {} profiles created, {} scores \
         changed, {} removed",
        diff.formats_created.len(),
        diff.profiles_created.len(),
        diff.scores_changed.len(),
        diff.formats_removed.len()
    )
}

#[cfg(test)]
mod tests;
