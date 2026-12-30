//! The renderer: provisioned over `metrics.render` with the generated dashboards and the
//! datasource it reads the store through, and the key it reads with, minted for it alone at
//! each provisioning, kept only as its digest, and taken nowhere but at the query endpoint.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_ports::service::{Dashboard, Datasource, Handed, Provisioning, Rendering};

use serde::{Deserialize, Serialize};

use crate::app::admitting::{Caller, Door};
use crate::app::targets::{spoken, Spoken};
use crate::app::Ctx;
use crate::config::paths::METRICS_RENDERER;
use crate::error::codes::automation::QUERY_REFUSED;
use crate::error::{Problem, Remedy, State};
use crate::notify::events::Served;
use crate::ports::digest::sha256;
use crate::wiring::Fillers;

/// Where the renderer reads the store, on the listener containers reach.
pub const QUERY: &str = "/api/metrics/query";

/// The digest of the key the renderer reads with, where one was minted, and the datasource
/// it was handed with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Keyed {
    /// The renderer's key, as its SHA-256.
    #[serde(default)]
    pub key: Option<String>,
    /// The query address it was handed.
    #[serde(default)]
    pub address: Option<String>,
    /// The certificate digest it was handed to pin.
    #[serde(default)]
    pub pin: Option<String>,
    /// The service whose capability it was provisioned over.
    #[serde(default)]
    pub of: Option<String>,
}

/// The renderer as the core asks it, over `metrics.render`, and the plugin filling it, by
/// its id: nothing where nothing fills the capability, or its filler speaks no contract or
/// cannot be asked over it.
pub(super) async fn asked(ctx: &Ctx, fillers: &Fillers) -> Option<(String, Arc<dyn Rendering>)> {
    let (filler, _) = fillers.filling(render::CAPABILITY)?;
    let named = filler.brought_by().unwrap_or(&filler.id).to_owned();
    match spoken(ctx, filler, render::CAPABILITY, render::MAJOR).await {
        Spoken::Over(adapter) => Some((named, Arc::new(render::Adapter(adapter)))),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// Provision `renderer`, which the service `of` speaks, with `dashboards` and the datasource it
/// reads the store through, at the address and certificate `told` says, a key minted for it at each provisioning, unless `whole` is not asked and it already holds
/// them with a key still kept for the address and certificate it would be handed; on a
/// rehearsal, only what that would change, with a key no one keeps.
///
/// # Errors
///
/// Why it was not provisioned: no key minted or kept, or its refusal.
pub(super) async fn provisioned(
    ctx: &Ctx,
    (of, renderer, told): (&str, &dyn Rendering, &Served),
    dashboards: &[Dashboard],
    whole: bool,
) -> Result<Handed, String> {
    let address = format!("{}{QUERY}", told.base);
    let path = at(ctx).ok_or_else(|| "there is nowhere to keep its key".to_owned())?;
    let kept = crate::settings::kept::read::<Keyed>(&path).unwrap_or_default();
    let handed = kept.key.is_some()
        && kept.address.as_deref() == Some(address.as_str())
        && kept.pin.as_deref() == Some(told.pin.as_str())
        && kept.of.as_deref() == Some(of);
    if !whole && handed {
        let held = renderer
            .dashboards()
            .await
            .map_err(|failure| failure.to_string())?;
        if super::proving::drifted(&held, dashboards).is_empty() {
            return Ok(Handed::Unchanged);
        }
    }
    let key = crate::secret::generate(ctx.seams.random.as_ref())
        .ok_or_else(|| crate::secret::NO_RANDOMNESS_FOR_PASSWORD.to_owned())?;
    let provisioning = Provisioning {
        dashboards: dashboards.to_vec(),
        datasource: Datasource {
            address: address.clone(),
            key: key.clone(),
            pin: told.pin.clone(),
        },
        dry_run: ctx.dry_run,
    };
    let answered = renderer
        .provision(&provisioning)
        .await
        .map_err(|failure| failure.to_string())?;
    if !ctx.dry_run {
        crate::settings::kept::changed(&path, &mut |kept: &mut Keyed| {
            *kept = Keyed {
                key: Some(sha256(&key)),
                address: Some(address.clone()),
                pin: Some(told.pin.clone()),
                of: Some(of.to_owned()),
            };
            Ok(())
        })
        .map_err(|failure| failure.to_string())?;
    }
    Ok(answered)
}

/// The renderer's key an act took back before it stopped the renderer, where it took one.
#[derive(Debug, Default)]
#[must_use]
pub(crate) struct Taken(Option<Keyed>);

impl Taken {
    /// `refused`, which ended the act part of the way: the key given back where its renderer
    /// stays the one in force, and otherwise how the one in force is given a key.
    pub(crate) fn refusing(self, ctx: &Ctx, refused: Box<Problem>) -> Box<Problem> {
        let Some(kept) = self.0 else {
            return refused;
        };
        if stays(ctx, &kept) && given_back(ctx, &kept) {
            return refused;
        }
        Box::new(
            (*refused).or_try(
                Remedy::new(
                    "Give the metrics renderer a key again: until it has one, its charts stay blank",
                )
                .with_detail("lemonfiber seed"),
            ),
        )
    }
}

/// What `service` is without until it is provisioned, once an act puts it in force as what
/// fills `capability`: nothing where that is not the metrics renderer, or it holds the key.
pub(crate) fn unkeyed(ctx: &Ctx, capability: &str, service: &str) -> Option<String> {
    let holding = || keyed(ctx).is_ok_and(|held| held.iter().any(|of| of == service));
    (capability == render::CAPABILITY && !holding()).then(|| {
        format!(
            "{service} starts without a key to the household's numbers, and its charts stay blank \
             until it has one; lemonfiber seed gives it one"
        )
    })
}

/// Forget the renderer's key where one of `services` was provisioned with it, so what it asks
/// from now on is refused until it is provisioned again.
///
/// # Errors
///
/// Where the key cannot be read or written, which leaves it standing.
pub(crate) fn forgotten(ctx: &Ctx, services: &[&str]) -> Result<(), crate::config::store::Failure> {
    taken_back(ctx, services).map(drop)
}

/// [`forgotten`], with what was kept of the key, for an act that may not get through.
///
/// # Errors
///
/// As [`forgotten`].
pub(crate) fn taken_back(
    ctx: &Ctx,
    services: &[&str],
) -> Result<Taken, crate::config::store::Failure> {
    let mut taken = Taken::default();
    let Some(path) = at(ctx) else {
        return Ok(taken);
    };
    crate::settings::kept::changed(&path, &mut |kept: &mut Keyed| {
        if kept.of.as_deref().is_some_and(|of| services.contains(&of)) {
            taken = Taken(Some(std::mem::take(kept)));
        }
        Ok(())
    })?;
    Ok(taken)
}

/// Whether the renderer `kept` was minted for is installed and no choice of the operator's, as
/// it is written now, stops it; not where any of that cannot be read.
fn stays(ctx: &Ctx, kept: &Keyed) -> bool {
    let (Some(of), Ok(manifest), Ok(register)) = (
        kept.of.as_ref(),
        ctx.stack.checked_manifest(ctx.today()),
        crate::app::plugins::read(ctx),
    ) else {
        return false;
    };
    let installed = register.installed();
    let chosen = crate::app::targets::chosen_fillers(ctx);
    installed
        .iter()
        .flat_map(|one| &one.services)
        .any(|placed| placed.service == *of)
        && !crate::wiring::replaced(&manifest, installed, &chosen).contains(of)
}

/// Keep `kept` again where no other key was minted since: whether it is kept.
fn given_back(ctx: &Ctx, kept: &Keyed) -> bool {
    let mut again = false;
    let written = at(ctx).map(|path| {
        crate::settings::kept::changed(&path, &mut |now: &mut Keyed| {
            again = now.key.is_none();
            if again {
                now.clone_from(kept);
            }
            Ok(())
        })
    });
    again && matches!(written, Some(Ok(())))
}

/// The one service whose key reads the store, where one was made.
///
/// # Errors
///
/// Where the key cannot be read.
pub(crate) fn keyed(ctx: &Ctx) -> Result<Vec<String>, crate::config::store::Failure> {
    let Some(path) = at(ctx) else {
        return Ok(Vec::new());
    };
    Ok(keyed_at(&path)?.into_keys().collect())
}

/// The one service whose key the file at `path` holds, where one does, with the key's digest.
///
/// # Errors
///
/// Where it cannot be read.
pub(crate) fn keyed_at(
    path: &std::path::Path,
) -> Result<BTreeMap<String, String>, crate::config::store::Failure> {
    let kept: Keyed = crate::settings::kept::read(path)?;
    Ok(kept.of.zip(kept.key).into_iter().collect())
}

/// Have the file at `path` hold no key, whatever it holds.
///
/// # Errors
///
/// Where it cannot be written.
pub(crate) fn emptied(path: &std::path::Path) -> Result<(), crate::config::store::Failure> {
    crate::settings::kept::emptied::<Keyed>(path)
}

/// Where the digest is kept, where anywhere is configured.
pub(super) fn at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, METRICS_RENDERER)
}

/// Take `presented` where it is the renderer's key, counted as an answer from `from` like
/// any key presented.
///
/// # Errors
///
/// [`QUERY_REFUSED`] where it is not, and the wait wrong answers have earned where they
/// have.
pub(super) async fn admitted(
    ctx: &Ctx,
    presented: &str,
    from: Option<IpAddr>,
) -> Result<(), Box<Problem>> {
    let now = ctx.seams.clock.now();
    let attempts = &ctx.admitting.attempts;
    let ticket = attempts
        .taken_at_a_key(from, now)
        .await
        .map_err(Caller::held)?;
    if !holds(ctx, presented) {
        return Err(refused());
    }
    attempts.right(&ticket, Door::Key, now).await;
    Ok(())
}

/// Whether `presented` is the key the renderer was minted: none where whose it is was not kept.
pub(super) fn holds(ctx: &Ctx, presented: &str) -> bool {
    let presented = sha256(presented);
    at(ctx)
        .and_then(|path| crate::settings::kept::read::<Keyed>(&path).ok())
        .filter(|kept| kept.of.is_some())
        .and_then(|kept| kept.key)
        .is_some_and(|digest| crate::ports::digest::same(&digest, &presented))
}

/// The refusal of a query that came without the renderer's key.
fn refused() -> Box<Problem> {
    Box::new(
        Problem::new(
            QUERY_REFUSED,
            "That key was minted for no renderer".to_owned(),
            "Nothing was read.",
            Remedy::new("Provision the renderer again, so it is handed its key"),
        )
        .in_state(State::Guided),
    )
}
