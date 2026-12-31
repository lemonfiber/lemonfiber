//! Claiming the parts in front of the services a first start started, as a seed claims
//! them.

use futures_util::future::OptionFuture;

use super::recording::{record_not_ours, recorded_ours, reread};
use super::{asked, claimables, connection, one, ours, Claimable, NOBODY};
use crate::app::Ctx;
use crate::error::Reason;
use crate::ports::service::Owner;
use crate::seed::{State, Wiring};

/// One claim a first start asked, or on a rehearsal would ask.
#[derive(Debug)]
pub(crate) struct Asked {
    /// The service claimed.
    pub(crate) part: String,
    /// The service speaking `owner.claim` for it.
    pub(crate) adapter: String,
    /// How the part stands, as a seed reports it.
    pub(crate) wiring: Wiring,
    /// Whether lemonfiber's record says it holds the part and its adapter did not say for
    /// certain who does.
    pub(crate) unconfirmed: bool,
    /// Why the part and what started with it did not come up, where that is why it was not
    /// claimed.
    pub(crate) unready: Option<Reason>,
    /// Each upstream its claim started again whose sibling was left as it is, as a seed
    /// reports one.
    pub(crate) beside: Vec<Wiring>,
}

impl Asked {
    /// Why nobody it trusts holds the part, where a start may not leave it running: open
    /// still, a claim that failed, or an adapter that did not answer. Nothing where it is
    /// lemonfiber's, where somebody else holds it, where a rehearsal only said so, or where
    /// lemonfiber's record says it holds it and who does could not be checked.
    pub(crate) fn unheld(&self) -> Option<Reason> {
        if self.unconfirmed {
            return None;
        }
        self.judged()
    }

    /// Why who holds the part could not be checked, where lemonfiber's record says it holds
    /// it and its adapter did not say for certain who does; a start leaves it running.
    pub(crate) fn unchecked(&self) -> Option<Reason> {
        if !self.unconfirmed {
            return None;
        }
        self.judged()
    }

    /// Why the part's state says nobody it trusts holds it.
    fn judged(&self) -> Option<Reason> {
        if self.unready.is_some() {
            return self.unready.clone();
        }
        match &self.wiring.state {
            State::Wired
            | State::AlreadyWired
            | State::Refused { .. }
            | State::WouldWire { .. } => None,
            State::Failed { detail } => Some(detail.clone().into()),
            State::Skipped { reason } | State::Unmatched { reason } => Some(reason.clone().into()),
            _ => Some(super::opened(&self.part).into()),
        }
    }
}

/// Each part claimed over `owner.claim`, whatever the record of what lemonfiber holds says
/// of it.
///
/// # Errors
///
/// Returns why, where the stack or what is installed cannot be read.
pub(crate) fn claimable_parts(ctx: &Ctx) -> Result<Vec<String>, String> {
    let fillers = crate::seed::run::read_watched(ctx)
        .map(|(watched, _)| watched.addressed)
        .map_err(|problem| problem.with_why())?;
    Ok(claimables(&fillers)
        .map(|one| one.part.id.clone())
        .collect())
}

/// Each of `services` that is a part claimed over `owner.claim`, or the adapter in front
/// of one, whose adapter answers that lemonfiber or somebody else holds the part; none
/// whose adapter cannot be asked, does not answer, or answers that the part is open
/// or still settling. Beside them, each part the baseline recorded as lemonfiber's whose
/// adapter answers open or somebody else's, which is recorded as not lemonfiber's then, so
/// a later answer that says nothing cannot leave it running on that record; a part whose
/// adapter answers lemonfiber holds it is recorded as lemonfiber's.
///
/// # Errors
///
/// Returns why, where the stack or what is installed cannot be read.
pub(crate) async fn held_among(
    ctx: &Ctx,
    services: &[String],
) -> Result<(Vec<String>, Vec<String>), String> {
    let fillers = crate::seed::run::read_watched(ctx)
        .map(|(watched, _)| watched.addressed)
        .map_err(|problem| problem.with_why())?;
    let (mut baseline, lost) = crate::seed::run::load_baseline(ctx).starting();
    let (at, mut rereading) = (ctx.stamp(), false);
    let (mut held, mut revoked) = (Vec::new(), Vec::new());
    for claimable in claimables(&fillers)
        .filter(|one| services.contains(&one.part.id) || services.contains(&one.speaker.id))
    {
        let adapter = asked(ctx, claimable.speaker).await;
        let owner = OptionFuture::from(adapter.as_ref().map(|one| super::held(one))).await;
        let id = claimable.part.id.as_str();
        let was = recorded_ours(&baseline, id);
        let installed_at = claimable.speaker.installed_at;
        rereading |= reread(&mut baseline, (id, installed_at, at), owner.as_ref());
        if was && !recorded_ours(&baseline, id) {
            revoked.push(claimable.part.id.clone());
        }
        if matches!(owner, Some(Ok(Owner::Ours | Owner::Theirs))) {
            held.extend([claimable.part.id.clone(), claimable.speaker.id.clone()]);
        }
    }
    if rereading && !lost && !ctx.dry_run {
        crate::seed::run::save_baseline(ctx, &baseline);
    }
    Ok((held, revoked))
}

/// Each part claimed over `owner.claim` in front of one of `started`, or that is one of
/// them, read among every service whether held back or owed a proof, so a part is claimed
/// before any proof is asked of what fronts it, claimed as a seed claims it, the baseline
/// recording each lemonfiber holds; on a rehearsal, each named as one it would claim, and
/// none asked, those the baseline records as lemonfiber's said held already. Where
/// `unready` says why they did not come up, each is skipped for that reason but one the
/// baseline records as lemonfiber's whose adapter, asked once, says for certain who holds
/// it, which is claimed as any other. Each the baseline records as lemonfiber's whose
/// adapter does not say for certain who holds it is said unconfirmed. Each of `revoked`,
/// found not lemonfiber's earlier in the start, is taken as not lemonfiber's whatever the
/// baseline kept of that.
///
/// # Errors
///
/// Why not, where the stack or the record of what is installed cannot be read to find
/// them.
pub(crate) async fn claimed_at_start(
    ctx: &Ctx,
    started: &[String],
    (unready, revoked): (Option<&Reason>, &[String]),
) -> Result<Vec<Asked>, String> {
    let (watched, _) = crate::seed::run::read_watched(ctx).map_err(|problem| problem.with_why())?;
    let (installed, fillers) = (watched.installed, watched.addressed);
    let fronting = |claimable: &Claimable<'_>| {
        started.contains(&claimable.part.id) || started.contains(&claimable.speaker.id)
    };
    let found: Vec<Claimable<'_>> = claimables(&fillers).filter(fronting).collect();
    let mut claimed = Vec::new();
    if ctx.dry_run {
        let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
        for claimable in found {
            let state = if ours(
                &baseline,
                &claimable.part.id,
                claimable.speaker.installed_at,
            ) {
                State::AlreadyWired
            } else {
                State::WouldWire {
                    yours: Some(NOBODY.to_owned()),
                    ours: None,
                }
            };
            claimed.push(said(
                claimable,
                (
                    Wiring::settled(connection(&claimable.part.name), state),
                    Vec::new(),
                ),
                false,
            ));
        }
        return Ok(claimed);
    }
    let (mut baseline, lost) = crate::seed::run::load_baseline(ctx).starting();
    let at = ctx.stamp();
    for id in revoked {
        if recorded_ours(&baseline, id) {
            record_not_ours(&mut baseline, id, at);
        }
    }
    for claimable in found {
        let recorded = ours(
            &baseline,
            &claimable.part.id,
            claimable.speaker.installed_at,
        );
        let speaker = if unready.is_none() || recorded {
            asked(ctx, claimable.speaker).await
        } else {
            None
        };
        let read = match (unready, speaker.as_ref()) {
            (Some(_), Some(speaker)) => Some(super::held(speaker).await),
            _ => None,
        };
        let installed_at = claimable.speaker.installed_at;
        reread(
            &mut baseline,
            (&claimable.part.id, installed_at, at),
            read.as_ref(),
        );
        let recorded = ours(&baseline, &claimable.part.id, installed_at);
        let answered = matches!(read, Some(Ok(Owner::Open | Owner::Ours | Owner::Theirs)));
        if let Some(why) = unready.filter(|_| !answered) {
            let state = State::Skipped { reason: why.why() };
            let wiring = Wiring::settled(connection(&claimable.part.name), state);
            claimed.push(Asked {
                unready: Some(why.clone()),
                ..said(claimable, (wiring, Vec::new()), recorded)
            });
            continue;
        }
        let (wiring, certain, beside) = one(
            ctx,
            (&fillers, &installed),
            (claimable, speaker),
            (&mut baseline, at),
            None,
        )
        .await;
        claimed.push(said(claimable, (wiring, beside), recorded && !certain));
    }
    if !lost {
        crate::seed::run::save_baseline(ctx, &baseline);
    }
    Ok(claimed)
}

/// `wiring`, the claim of `claimable`, with each upstream it started again whose sibling
/// was left as it is `beside` it, `unconfirmed` where lemonfiber's record says it holds the
/// part and its adapter did not say for certain who does.
fn said(
    claimable: Claimable<'_>,
    (wiring, beside): (Wiring, Vec<Wiring>),
    unconfirmed: bool,
) -> Asked {
    Asked {
        part: claimable.part.id.clone(),
        adapter: claimable.speaker.id.clone(),
        wiring,
        unconfirmed,
        unready: None,
        beside,
    }
}

#[cfg(test)]
mod tests;
