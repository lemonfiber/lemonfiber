//! A replacement that did not get to its end, taken there before anything replaces the same
//! secret again: the store keeps one value beside the one in force, and that is the one the
//! service is known to have taken.

use super::taken::{concluded, proof, Made};
use super::Amid;
use crate::app::Ctx;
use crate::credential::{Rotation, Settled};
use crate::instant::Instant;
use crate::journal::Kind;
use crate::plugin::{Installed, Secret};
use crate::seed::{State, Wiring};

/// Every replacement of a secret of `installed`'s that did not get to its end, taken there.
/// Nothing on a rehearsal.
pub(crate) async fn settled(ctx: &Ctx, installed: &[Installed], amid: &Amid<'_>) -> Vec<Wiring> {
    if ctx.dry_run {
        return Vec::new();
    }
    let mut wirings = Vec::new();
    for owner in installed {
        for secret in &owner.declared.secrets {
            let name = format!("{} {}", owner.plugin, secret.id);
            let Some(rotation) = finished(ctx, &name, (owner, secret), amid).await else {
                continue;
            };
            wirings.push(Wiring::settled(
                format!("{name}, replaced earlier"),
                match rotation.settled {
                    Settled::Replaced { .. } | Settled::Unchecked { .. } => State::Wired,
                    Settled::ReplacedUnproven { detail } => State::Skipped { reason: detail },
                    other => State::Failed {
                        detail: other.detail().unwrap_or_default(),
                    },
                },
            ));
        }
    }
    wirings
}

/// What stands in the way of replacing `secret` of `installed`, reported as `name`: an
/// earlier replacement its service has not taken, asked about once more.
pub(super) async fn standing(
    ctx: &Ctx,
    name: &str,
    held: (&Installed, &Secret),
    amid: &Amid<'_>,
) -> Option<Rotation> {
    let mut earlier = finished(ctx, name, held, amid).await?;
    if matches!(
        earlier.settled,
        Settled::Replaced { .. } | Settled::Unchecked { .. }
    ) {
        return None;
    }
    if let Settled::ReplacedUnproven { detail } = &mut earlier.settled {
        *detail = format!("it was not replaced again, since it was replaced earlier and {detail}");
    }
    Some(earlier)
}

/// What an earlier replacement of `secret` that did not get to its end came to: one not
/// written everywhere is, its service is asked whether it takes it, one it takes is given to
/// the copies, and one it refuses is put back. Nothing where every one did.
async fn finished(
    ctx: &Ctx,
    name: &str,
    (installed, secret): (&Installed, &Secret),
    amid: &Amid<'_>,
) -> Option<Rotation> {
    let setting = crate::settings::named(&installed.plugin, &secret.id);
    let secrets = crate::settings::Stores::of(ctx).secrets;
    if !secrets.is_unsettled(&setting) {
        return None;
    }
    let Some(at) = replaced_at(ctx, &setting) else {
        let detail = format!(
            "it is not known whether {service} takes the value in force, and the record of when \
             it was replaced could not be read. The value before it is kept. {product} seed asks \
             {service} once that record can be read.",
            service = secret.of,
            product = crate::PRODUCT,
        );
        return Some(Rotation::unreached(name, &detail, Vec::new()));
    };
    let unwritten = secrets
        .value(&setting)
        .filter(|_| secrets.is_unwritten(&setting));
    if let Some(value) = unwritten {
        let held = (installed, secret);
        return Some(super::carried(ctx, name, held, (value, Some(at)), amid).await);
    }
    let made = Made {
        name,
        installed,
        secret,
        at,
    };
    let nothing = (Vec::new(), Vec::new(), "");
    Some(concluded(ctx, &made, proof(installed, secret), nothing, amid).await)
}

/// The stamp what is held under `setting` was last replaced under.
fn replaced_at(ctx: &Ctx, setting: &str) -> Option<Instant> {
    let journal =
        crate::app::recover::journal_at(&crate::app::targets::layout(ctx)?.journal()).ok()?;
    journal
        .changes()
        .iter()
        .rev()
        .find(|change| matches!(&change.kind, Kind::Secret { name, .. } if name == setting))
        .map(|change| change.at)
}
