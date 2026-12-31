//! What claiming a part as install proves comes to, and what the baseline records of it.

use super::claiming::{claimed, claimed_seen, held};
use super::coded::Coded;
use super::recording;
use super::{Ctx, Reaching};
use crate::plugin::Installed;
use crate::ports::service::{Failure, Owner};

/// What claiming a part as install proves it came to.
#[derive(Debug)]
pub(crate) enum Installing {
    /// Who holds the part once claimed, or why it could not be asked.
    Answered(Result<Owner, Failure>),
    /// The part is open and nobody entered the code its claim takes, as said.
    Unentered(String),
}

/// Claim `part`, the adapter `placed` of `installed`, as install proves it: with the codes
/// it takes, asked of the operator while the part is open, where it takes any; said open
/// naming each code where nobody entered one. The baseline records the part as
/// lemonfiber's where the adapter then says lemonfiber holds it.
pub(crate) async fn claimed_as_installed(
    ctx: &Ctx,
    installed: &Installed,
    placed: &crate::plugin::Placed,
    reaching: Reaching<'_>,
) -> Installing {
    let (installing, seen_open) = installed_claim(ctx, installed, placed, reaching).await;
    let observed = match &installing {
        Installing::Answered(Ok(owner)) => Some(Ok(*owner)),
        Installing::Unentered(_) => Some(Ok(Owner::Open)),
        Installing::Answered(Err(_)) => seen_open.then_some(Ok(Owner::Open)),
    };
    if !ctx.dry_run {
        let part = installed.upstream_of(placed).unwrap_or(placed);
        let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
        let changed = recording::reread(
            &mut baseline,
            (&part.service, installed.installed_at, ctx.stamp()),
            observed.as_ref(),
        );
        if changed && !lost {
            super::super::save_baseline(ctx, &baseline);
        }
    }
    installing
}

/// What [`claimed_as_installed`] came to, before anything is recorded of it, and whether
/// the part was read open before it or after its claim was refused.
async fn installed_claim(
    ctx: &Ctx,
    installed: &Installed,
    placed: &crate::plugin::Placed,
    reaching: Reaching<'_>,
) -> (Installing, bool) {
    let Some(coded) = Coded::placed(installed, placed) else {
        let (owner, open) = claimed_seen(reaching).await;
        return (Installing::Answered(owner), open);
    };
    let unkept = |detail: String| Failure::Refused {
        service: placed.service.clone(),
        detail,
    };
    match held(reaching.part).await {
        Ok(Owner::Open) => {}
        Ok(Owner::Theirs) => {
            let kept = coded.unneeded(ctx).map(|()| Owner::Theirs);
            return (Installing::Answered(kept.map_err(unkept)), false);
        }
        other => return (Installing::Answered(other), false),
    }
    let installing = match coded.lapse(ctx).and_then(|()| coded.entered(ctx)) {
        Err(detail) => Installing::Answered(Err(unkept(detail))),
        Ok(false) => Installing::Unentered(coded.unentered(placed.called())),
        Ok(true) => {
            let owner = claimed(reaching).await;
            if matches!(owner, Ok(Owner::Ours)) {
                let part = installed.upstream_of(placed).unwrap_or(placed);
                recording::claimed_now(ctx, (&part.service, installed.installed_at));
            }
            Installing::Answered(match owner.as_ref().map(|_| coded.removed(ctx)) {
                Ok(Err(detail)) => Err(unkept(detail)),
                _ => owner,
            })
        }
    };
    (installing, true)
}
