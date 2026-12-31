//! Every answer an installed plugin's adapter gave outside its contract, kept beside the
//! install record until a proof the plugin passes clears it, or a restore of the whole stack
//! brings every plugin back as it was.
//!
//! A plugin with an answer kept against a capability fills none of it meanwhile, and a
//! record that cannot be read is no proof that nothing was kept, so it fills nothing
//! either.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_contract::client::Witness;

use crate::error::Problem;
use crate::plugin::Nonconforming;

use super::super::Ctx;

/// Every answer kept, or nothing where nowhere is configured to keep them.
///
/// # Errors
///
/// Where the record cannot be read. It is never read as nothing kept.
pub(crate) fn held(ctx: &Ctx) -> Result<Vec<Nonconforming>, Box<Problem>> {
    let Some(at) = kept_at(ctx) else {
        return Ok(Vec::new());
    };
    match std::fs::read_to_string(&at) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(Box::new(super::unrecorded(&at, &why.to_string()))),
        Ok(text) => serde_json::from_str(&text)
            .map_err(|why| Box::new(super::unrecorded(&at, &why.to_string()))),
    }
}

/// Whether `plugin` may fill `capability`: nothing is kept against it for that
/// capability, and the record says so.
pub(crate) fn fills(ctx: &Ctx, plugin: &str, capability: &str) -> bool {
    against(ctx, plugin, capability).is_none()
}

/// What keeps `plugin` from filling `capability`, in words: the answer kept against it, or
/// that the record cannot be read. Nothing where nothing does.
pub(crate) fn against(ctx: &Ctx, plugin: &str, capability: &str) -> Option<String> {
    match held(ctx) {
        Ok(kept) => kept
            .iter()
            .find(|one| one.plugin == plugin && one.capability == capability)
            .map(Nonconforming::said),
        Err(unread) => Some(format!("{}. {}", unread.summary, unread.meaning)),
    }
}

/// Take every answer kept against `plugin` off the record.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(crate) fn cleared(ctx: &Ctx, plugin: &str) -> Result<(), Box<Problem>> {
    let mut held = held(ctx)?;
    if !held.iter().any(|one| one.plugin == plugin) {
        return Ok(());
    }
    held.retain(|one| one.plugin != plugin);
    super::super::record::keep(kept_at(ctx).as_deref(), &held)
}

/// Take every answer off the record, readable or not: each plugin may be another version now.
pub(crate) fn forgotten(ctx: &Ctx) {
    let _ = kept_at(ctx).map(std::fs::remove_file);
}

/// What was held against one version of a plugin, lifted while another version of it answers
/// in its place.
#[derive(Debug)]
pub(crate) struct Lifted {
    plugin: String,
    kept: Vec<Nonconforming>,
    /// What the credential its adapter signs in with is recorded for, where its upstream had
    /// not refused that one.
    credential: Option<String>,
}

/// Lift every answer kept against `plugin`, so that the version coming on is asked, for an
/// adapter that signs in with the credential recorded for `credential`. A record that cannot
/// be read stays as it is.
pub(crate) fn lifted(ctx: &Ctx, plugin: &str, credential: Option<String>) -> Lifted {
    let mut kept = held(ctx).unwrap_or_default();
    kept.retain(|one| one.plugin == plugin);
    let _ = cleared(ctx, plugin);
    Lifted {
        plugin: plugin.to_owned(),
        kept,
        credential: credential.filter(|one| !super::super::targets::last_refused(ctx, one)),
    }
}

/// Hold what was `lifted` against its plugin again, the version it was held against being on
/// again, and nothing the version between them gave cause for. Best effort: what cannot be
/// written is asked of it once more.
pub(crate) fn laid_again(ctx: &Ctx, lifted: Lifted) {
    if let Some(credential) = &lifted.credential {
        super::super::targets::taken_now(ctx, credential);
    }
    if let Ok(mut held) = held(ctx) {
        held.retain(|one| one.plugin != lifted.plugin);
        held.extend(lifted.kept);
        let _ = super::super::record::keep(kept_at(ctx).as_deref(), &held);
    }
}

/// Who is told when `plugin`'s adapter answers `capability` outside its contract, and, for one
/// that signs in with the credential recorded for `credential`, where its upstream refuses
/// that one.
pub(crate) fn witness(
    ctx: &Ctx,
    plugin: &str,
    capability: &str,
    credential: Option<&str>,
) -> Arc<dyn Witness> {
    Arc::new(Keeping {
        credential: credential.map(str::to_owned),
        ctx: ctx.clone(),
        plugin: plugin.to_owned(),
        capability: capability.to_owned(),
    })
}

/// Keeps each answer outside the contract against the plugin and capability it was
/// asked as.
struct Keeping {
    ctx: Ctx,
    plugin: String,
    capability: String,
    /// What the credential the adapter signs in with is recorded for, where one is.
    credential: Option<String>,
}

/// The operation whose refusal is about the key it was asked about, not about the credential
/// it was asked with.
const PROVING_A_KEY: &str = "answers_to";

impl Witness for Keeping {
    fn credential_refused(&self, operation: &str) {
        if let Some(credential) = self
            .credential
            .as_deref()
            .filter(|_| operation != PROVING_A_KEY)
        {
            super::super::targets::refused_now(&self.ctx, credential);
        }
    }

    fn nonconforming(&self, operation: &str, why: &str) {
        let answered = Nonconforming {
            plugin: self.plugin.clone(),
            capability: self.capability.clone(),
            operation: operation.to_owned(),
            why: why.to_owned(),
            at: self.ctx.stamp(),
        };
        let _ = kept(&self.ctx, answered);
    }
}

/// Keep `answered` beside every answer kept before it, the latest standing for an
/// operation asked more than once.
///
/// A record that cannot be read is left as it is: written over, it would lose every
/// answer it held.
fn kept(ctx: &Ctx, answered: Nonconforming) -> Result<(), Box<Problem>> {
    let mut held = held(ctx)?;
    held.retain(|one| {
        !(one.plugin == answered.plugin
            && one.capability == answered.capability
            && one.operation == answered.operation)
    });
    held.push(answered);
    super::super::record::keep(kept_at(ctx).as_deref(), &held)
}

/// Where the record is kept: beside the install record.
fn kept_at(ctx: &Ctx) -> Option<PathBuf> {
    super::super::targets::beside_env(ctx, crate::config::paths::NONCONFORMING)
}

#[cfg(test)]
mod tests;
