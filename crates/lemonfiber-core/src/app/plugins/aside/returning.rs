//! The version an update took off, as undoing that update reads it.

use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::Value;

use crate::app::{Ctx, record};
use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::seeding::shipped_by;
use crate::plugin::{Installed, Secret};
use crate::ports::filesystem::{Beneath, Fault, Readable};

use super::{ABOUT, Aside, COMING, LEFT, SHIPPED};

/// A version kept, and where it is.
pub(in crate::app::plugins) struct Returning<'a> {
    /// What was kept of it.
    pub(in crate::app::plugins) aside: &'a Aside,
    /// Where.
    pub(in crate::app::plugins) at: &'a Path,
}

impl Returning<'_> {
    /// Where everything it shipped is.
    pub(in crate::app::plugins) fn shipped(&self) -> PathBuf {
        self.at.join(SHIPPED)
    }
}

/// The directory of each version kept.
pub(super) fn every(ctx: &Ctx) -> Vec<PathBuf> {
    super::root(ctx)
        .and_then(|root| std::fs::read_dir(root).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|one| {
            let name = one.file_name().to_string_lossy().into_owned();
            !name.ends_with(COMING) && !name.contains(LEFT)
        })
        .map(|one| one.path())
        .collect()
}

/// Whether what describes the version kept of `plugin`, where one is, can be read.
///
/// # Errors
///
/// Why it cannot be.
pub(in crate::app::plugins) fn readable(ctx: &Ctx, plugin: &str) -> Result<(), Box<Problem>> {
    let about = super::root(ctx).map(|root| root.join(plugin).join(ABOUT));
    record::read::<Option<Aside>>(about.as_deref()).map(|_| ())
}

/// The version of `plugin` the update stamped `at` took off, with where it is: nothing where
/// none is kept for that update, or it is kept no longer.
pub(in crate::app::plugins) fn earlier(
    ctx: &Ctx,
    plugin: &str,
    at: Instant,
) -> Option<(Aside, PathBuf)> {
    let kept = super::root(ctx)?.join(plugin);
    let aside: Aside = record::kept::<Option<Aside>>(Some(&kept.join(ABOUT)))?;
    (aside.stamp == at && !super::expiring::is_over(ctx, &aside)).then_some((aside, kept))
}

/// The name of each credential replaced since `returning` was kept, and the secret of the
/// version kept that it is of, where one is.
fn replaced<'a>(ctx: &Ctx, returning: &Returning<'a>) -> Vec<(&'a String, Option<&'a Secret>)> {
    let aside: &'a Aside = returning.aside;
    let secrets = crate::settings::Stores::of(ctx).secrets;
    let of = |name: &str| {
        let mut declared = aside.was.declared.secrets.iter();
        declared.find(|secret| crate::settings::named(&aside.was.plugin, &secret.id) == name)
    };
    aside
        .credentials
        .iter()
        .filter(|(name, kept)| secrets.fingerprint(name).as_ref() != Some(kept))
        .map(|(name, _)| (name, of(name)))
        .collect()
}

/// Each value a recipe captured anew since `returning` was kept, by name, with the service
/// that gave it and goes back to the one it had.
pub(in crate::app::plugins) fn captured_since(
    ctx: &Ctx,
    returning: &Returning<'_>,
) -> Vec<(String, String)> {
    replaced(ctx, returning)
        .into_iter()
        .filter_map(|(name, secret)| Some((name.clone(), secret?)))
        .filter(|(_, secret)| secret.captured && returning.aside.state.contains_key(&secret.of))
        .map(|(name, secret)| (name, secret.of.clone()))
        .collect()
}

/// The first credential replaced since `returning` was kept that only the data coming back
/// holds: of a service whose data goes back, which reads it from neither its environment
/// nor a starting file. A value a recipe captured is the service's own to give, and a code
/// is spent once it claimed the service, so neither is one.
pub(in crate::app::plugins) fn only_held_in_data(
    ctx: &Ctx,
    returning: &Returning<'_>,
) -> Option<String> {
    let (was, state) = (&returning.aside.was, &returning.aside.state);
    let held_in_data = |declared: Option<&Secret>| {
        declared.map_or(!state.is_empty(), |secret| {
            !secret.captured
                && secret.lapses_s.is_none()
                && state.contains_key(&secret.of)
                && !reads(was, secret, &returning.shipped())
        })
    };
    replaced(ctx, returning)
        .into_iter()
        .find(|(_, declared)| held_in_data(*declared))
        .map(|(name, _)| name.clone())
}

/// Whether putting back one change on the record gives `name` the value `returning` was kept
/// with: not where it was replaced again since, nor where that change left the record.
pub(in crate::app::plugins) fn one_change_away(
    ctx: &Ctx,
    returning: &Returning<'_>,
    name: &str,
) -> bool {
    let kept = returning.aside.credentials.get(name);
    let now = crate::settings::Stores::of(ctx).secrets.fingerprint(name);
    let replaced = |change: &crate::journal::Change| {
        matches!(
            &change.kind,
            crate::journal::Kind::Secret { name: one, previous, current, .. }
                if one == name && previous.as_ref() == kept && *current == now
        )
    };
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .is_some_and(|journal| journal.changes().iter().any(replaced))
}

/// Whether the service `secret` is of reads it from its environment or from a starting file
/// as `was` shipped it at `shipped`.
pub(super) fn reads(was: &Installed, secret: &Secret, shipped: &Path) -> bool {
    let from_its_environment = was
        .services
        .iter()
        .filter(|placed| placed.service == secret.of)
        .flat_map(|placed| placed.fields.env.values())
        .any(|value| matches!(value, Value::Secret(named) if named.secret == secret.id));
    from_its_environment
        || shipped_by(was, shipped)
            .unwrap_or_default()
            .iter()
            .filter(|file| file.service == secret.of)
            .flat_map(|file| crate::plugin::placeholding(&file.bytes))
            .any(|placeholder| placeholder.secret == secret.id)
}

/// Put the data `returning` holds back beneath `stack` in place of what is there, each
/// secret replaced since written over the older value in a starting file that names it. A
/// directory neither version says anything of may hold what people put there, so it stays.
///
/// # Errors
///
/// Why not, in the operator's words.
pub(in crate::app::plugins) async fn given_back(
    ctx: &Ctx,
    returning: &Returning<'_>,
    stack: &Path,
) -> Result<(), String> {
    let said = super::Said::of([&returning.aside.was, &returning.aside.to], stack);
    let of = (&said, &super::state::Unsaid::Stays);
    for (service, held) in &returning.aside.state {
        let copy = super::copy_of(returning.at, service);
        super::state::back(ctx, stack, (service, held), &copy, of)
            .await
            .map_err(|why| format!("the data of {service} could not be put back: {why}"))?;
    }
    reseeded(ctx, returning, stack)
}

/// Write each secret replaced since `returning` was kept into the starting files its data
/// brought back, on the line each file as shipped puts it on.
///
/// # Errors
///
/// Naming the file one could not be written into, and why.
fn reseeded(ctx: &Ctx, returning: &Returning<'_>, stack: &Path) -> Result<(), String> {
    let (was, confined) = (&returning.aside.was, ctx.seams.confined.as_ref());
    let secrets = crate::settings::Stores::of(ctx).secrets;
    let files = shipped_by(was, &returning.shipped()).unwrap_or_default();
    for file in files
        .iter()
        .filter(|file| returning.aside.state.contains_key(&file.service))
    {
        let at = crate::plugin::configuration(stack, &file.service).join(&file.path);
        let refused = |why: String| format!("{} could not be written: {why}", at.display());
        for placeholder in crate::plugin::placeholding(&file.bytes) {
            let name = crate::settings::named(&was.plugin, &placeholder.secret);
            let unchanged =
                secrets.fingerprint(&name).as_ref() == returning.aside.credentials.get(&name);
            let (false, Some(value)) = (unchanged, secrets.value(&name)) else {
                continue;
            };
            let current = match confined.read(&at, stack) {
                Beneath::Read(text) => text,
                Beneath::Absent => continue,
                Beneath::Escaped => return Err(refused("it is reached through a link".to_owned())),
            };
            let random = ctx.seams.random.as_ref();
            let written = crate::plugin::seeding::replaced(
                &file.bytes,
                current.as_bytes(),
                &placeholder.secret,
                value,
                random,
            )
            .map_err(Fault::new)
            .and_then(|text| {
                text.map_or(Ok(()), |text| {
                    confined.written(&at, stack, &text, Readable::Owner)
                })
            });
            written.map_err(|fault| refused(fault.message))?;
        }
    }
    Ok(())
}
