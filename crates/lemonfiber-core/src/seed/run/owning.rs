//! Claiming every part that belongs to whoever claims it first, over `owner.claim`.
//!
//! Such a part starts with nobody holding it, so whoever reaches it first takes it. Every
//! service speaking `owner.claim` is claimed by the adapter in front of it, with the
//! credential its plugin minted, and asked on every pass whether the claim still holds.
//!
//! A part claimed against an account outside the house is claimed with a code that
//! account issues instead, asked of the operator only when a claim finds the part open.
//!
//! A part found open again where lemonfiber recorded claiming it is claimed back by the
//! next start of it; a seed says it as drift and stops it again, as it stops every part it
//! finds held by nobody it trusts. A part somebody else holds is never taken.

mod carrying;
mod claiming;
mod coded;
mod recording;
mod resetting;
mod restarts;
mod starting;
mod unsure;

use std::collections::BTreeSet;

use futures_util::future::OptionFuture;

use lemonfiber_contract::capabilities::owner::claim;

use super::restarting::Restarting;
use super::Ctx;
use crate::app::targets::{spoken, Spoken};
use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::ports::service::{Failure, Owner, Ownership};
use crate::seed::{State, Wiring};
use crate::wiring::{Filler, Fillers};
pub(crate) use carrying::carried;
use claiming::claimed_seen;
pub(crate) use claiming::{claimed, held};
use claiming::{claimed_answering, closed, closed_unclaimed, unheld};
use coded::Coded;
pub(crate) use recording::{carried_back, claimed_under, forgotten, ours, unvouched};
use recording::{record_not_ours, record_ours};
pub(super) use resetting::put_back;
pub(crate) use restarts::{Left, Reaching, Restarted, Restarts, Shut};
#[cfg(test)]
pub(crate) use starting::Asked;
pub(crate) use starting::{claimable_parts, claimed_at_start, held_among};
pub(super) use unsure::said_unchecked;
use unsure::{unchecked, unlapsed};

/// The field of the baseline that records lemonfiber claimed a part.
pub(crate) const FIELD: &str = "claimed";

/// What the baseline records a claimed part as.
const OURS: &str = "ours";

/// What the baseline records a part as, once lemonfiber claimed it and a start, a seed or
/// a reset then found it open again or somebody else's.
const NOT_OURS: &str = "not-ours";

/// What a part nobody holds is, where a run says what it would do.
const NOBODY: &str = "nobody holds it";

/// One part that belongs to whoever claims it first: the service claimed, and the service
/// speaking `owner.claim` for it.
#[derive(Clone, Copy)]
pub(crate) struct Claimable<'f> {
    /// The service claimed: the upstream the speaker fronts, or the speaker itself.
    pub(crate) part: &'f Filler,
    /// The service speaking `owner.claim` for it, whose `upstream.json` holds the
    /// credential it is claimed with.
    pub(crate) speaker: &'f Filler,
}

/// Opting the account a part is claimed through out of what the outside service collects.
pub(crate) const OPTING: crate::app::needing::Needed = crate::app::needing::Needed {
    capability: claim::CAPABILITY,
    major: claim::MAJOR,
    operation: "opt_out",
};

/// Whether `speaker` declares a minor of `owner.claim` that holds `opt_out`.
pub(crate) fn opts(speaker: &Filler) -> bool {
    OPTING.reached_at(speaker.declares(claim::CAPABILITY, claim::MAJOR))
}

/// Every part here claimed over `owner.claim` that the operator's choices leave in its
/// form, each with the speaker as asked over the contract, or nothing where it cannot be
/// asked.
pub(crate) async fn parts<'f>(
    ctx: &Ctx,
    fillers: &'f Fillers,
) -> Vec<(Claimable<'f>, Option<claim::Adapter>)> {
    let mut found = Vec::new();
    for claimable in claimables(fillers) {
        found.push((claimable, asked(ctx, claimable.speaker).await));
    }
    found
}

/// Every part here claimed over `owner.claim` that the operator's choices leave in its
/// form, asking nothing.
fn claimables(fillers: &Fillers) -> impl Iterator<Item = Claimable<'_>> {
    fillers
        .services()
        .filter(|one| one.contracted(claim::CAPABILITY, claim::MAJOR) && !fillers.passed_over(one))
        .map(|speaker| Claimable {
            part: fillers.fronted_by(speaker).unwrap_or(speaker),
            speaker,
        })
}

/// `speaker` as asked over `owner.claim`, or nothing where it cannot be asked.
async fn asked(ctx: &Ctx, speaker: &Filler) -> Option<claim::Adapter> {
    match spoken(ctx, speaker, claim::CAPABILITY, claim::MAJOR).await {
        Spoken::Over(adapter) => Some(claim::Adapter(adapter)),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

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
        let (mut baseline, lost) = super::load_baseline(ctx).starting();
        let changed = recording::reread(
            &mut baseline,
            (&part.service, installed.installed_at, ctx.stamp()),
            observed.as_ref(),
        );
        if changed && !lost {
            super::save_baseline(ctx, &baseline);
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
        other => return (Installing::Answered(other), false),
    }
    let installing = match coded.lapse(ctx).and_then(|()| coded.entered(ctx)) {
        Err(detail) => Installing::Answered(Err(unkept(detail))),
        Ok(false) => Installing::Unentered(coded.unentered(placed.called())),
        Ok(true) => {
            let owner = claimed(reaching).await;
            Installing::Answered(match owner.as_ref().map(|_| coded.removed(ctx)) {
                Ok(Err(detail)) => Err(unkept(detail)),
                _ => owner,
            })
        }
    };
    (installing, true)
}

/// What the report calls a part's claim.
fn connection(name: &str) -> String {
    format!("{name} claimed")
}

/// Claim every part nobody holds, among the stack's services and `installed`'s, and say
/// how each stands, and what its stops of the parts it could not claim came to.
pub(super) async fn owned(
    ctx: &Ctx,
    fillers: &Fillers,
    installed: &[Installed],
    baseline: &mut Baseline,
) -> (Vec<Wiring>, Shut) {
    let at = ctx.stamp();
    let left = Left::default();
    let mut wirings = Vec::new();
    for (claimable, asked) in parts(ctx, fillers).await {
        let held =
            ours(baseline, &claimable.part.id, claimable.speaker.installed_at) && !ctx.dry_run;
        let (wiring, certain, _) = one(
            ctx,
            (fillers, installed),
            (claimable, asked),
            (baseline, at),
            Some(&left),
        )
        .await;
        wirings.push(if held && !certain {
            unchecked(&claimable.part.name, wiring)
        } else {
            wiring
        });
    }
    (wirings, left.into_inner().unwrap_or_default())
}

/// One part, asked once who holds it once that has settled, claimed where it is open and
/// lemonfiber has not claimed it before or, a first start's claim where `stopping` is
/// nothing, where lemonfiber claimed it before, and how it stands, the baseline recording
/// it held at `at` where it is lemonfiber's, and not held where it was recorded so and is
/// found open or somebody else's. Where `stopping`, a part nobody lemonfiber trusts holds
/// is stopped again, each service that stop left running added to it, but one the baseline
/// records as lemonfiber's whose adapter does not say for certain who holds it. Beside it,
/// whether its adapter said for certain who holds it, and, where not `stopping`, each
/// upstream a claim of it started again whose sibling was left as it is.
async fn one(
    ctx: &Ctx,
    (fillers, installed): (&Fillers, &[Installed]),
    (claimable, asked): (Claimable<'_>, Option<claim::Adapter>),
    (baseline, at): (&mut Baseline, Instant),
    stopping: Option<&Left>,
) -> (Wiring, bool, Vec<Wiring>) {
    let reclaiming = stopping.is_none();
    let own = Left::default();
    let left = stopping.unwrap_or(&own);
    let name = claimable.part.name.as_str();
    let id = claimable.part.id.as_str();
    let recorded = baseline.expected(id, FIELD).is_some();
    let coded = Coded::of(installed, claimable.speaker);
    let lapsed = coded
        .as_ref()
        .filter(|_| !ctx.dry_run)
        .map(|coded| coded.lapse(ctx));
    let owner = OptionFuture::from(asked.as_ref().map(|asked| held(asked))).await;
    let certain = matches!(owner, Some(Ok(Owner::Open | Owner::Ours | Owner::Theirs)));
    let unreached = (
        id,
        !reclaiming && (certain || !ours(baseline, id, claimable.speaker.installed_at)),
    );
    let wiring = match (lapsed, asked.as_ref(), owner) {
        (Some(Err(detail)), _, owner) => {
            let why = owner.as_ref().map_or_else(|| Some(not_known(name)), unheld);
            let wiring = unlapsed(claimable, owner.as_ref(), detail);
            match why {
                None => wiring,
                Some(why) => {
                    let state = closed_unclaimed((ctx, left), unreached, why, wiring.state).await;
                    Wiring::settled(connection(name), state)
                }
            }
        }
        (_, None, _) | (_, _, None) => {
            let why = not_known(name);
            let state = closed_unclaimed((ctx, left), unreached, why, unasked(name)).await;
            Wiring::settled(connection(name), state)
        }
        (_, Some(asked), Some(owner)) => {
            let restarted = Restarted {
                ctx,
                restarting: Restarting::of(fillers, claimable.speaker, asked.0.clone()),
                stops: unreached.1,
                left,
            };
            let reaching = Reaching {
                part: asked,
                restarts: &restarted,
            };
            let recorded = (recorded, reclaiming);
            owning(ctx, claimable, reaching, (recorded, owner), coded.as_ref()).await
        }
    };
    let wiring = match &asked {
        Some(asked) => opted(claimable, wiring, asked).await,
        None => wiring,
    };
    if matches!(wiring.state, State::Wired | State::AlreadyWired) {
        record_ours(baseline, (id, claimable.speaker.installed_at), at);
    } else if recorded && certain {
        record_not_ours(baseline, id, at);
    }
    let beside = own.into_inner().map(|shut| shut.held).unwrap_or_default();
    (wiring, certain, beside)
}

/// `wiring`, warning, where it is a part just claimed whose speaker declares `opt_out`, of
/// each opt-out `asked` answers its account does not hold, or that it could not be asked;
/// as it is anywhere else, and where every one is held or the part keeps none.
async fn opted(claimable: Claimable<'_>, mut wiring: Wiring, asked: &claim::Adapter) -> Wiring {
    if wiring.state != State::Wired || !opts(claimable.speaker) {
        return wiring;
    }
    let name = claimable.part.name.as_str();
    let breakage = match asked.opt_out().await {
        Ok(unheld) => unheld
            .iter()
            .map(|one| {
                let problem = crate::doctor::owned::shared(name, one);
                format!(
                    "{} ({})",
                    problem.summary,
                    problem.detail.unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join("; "),
        Err(Failure::Unsupported { .. }) => String::new(),
        Err(failure) => format!("{name} could not be asked to opt its account out: {failure}"),
    };
    if !breakage.is_empty() {
        wiring.escalate(
            breakage,
            "run lemonfiber doctor later, which asks again on every run, or turn the opt-out \
             on in the outside account's privacy settings"
                .to_owned(),
        );
    }
    wiring
}

/// One part, which `owner` says holds it once that has settled: claimed where it is open,
/// lemonfiber has not claimed it before and the run is not one that only says what it
/// would do, with its `coded` codes where it takes any; where it was `recorded` as claimed
/// and is found open, said drifted, or claimed again `reclaiming`. A part lemonfiber or
/// somebody else holds is asked no claim.
async fn owning(
    ctx: &Ctx,
    claimable: Claimable<'_>,
    reaching: Reaching<'_>,
    ((recorded, reclaiming), owner): ((bool, bool), Result<Owner, Failure>),
    coded: Option<&Coded<'_>>,
) -> Wiring {
    let name = claimable.part.name.as_str();
    let claims = (!recorded || reclaiming) && !ctx.dry_run;
    let state = match owner {
        Ok(Owner::Ours) => State::AlreadyWired,
        Ok(Owner::Open) if claims => {
            let Some(coded) = coded else {
                return Wiring::settled(
                    connection(name),
                    answered(claimable, claimed(reaching).await),
                );
            };
            return claimed_with(ctx, claimable, reaching, coded).await;
        }
        Ok(Owner::Open) if recorded => {
            return drifted(name, closed(reaching, Ok(Owner::Open)).await)
        }
        Ok(Owner::Open) => State::WouldWire {
            yours: Some(NOBODY.to_owned()),
            ours: None,
        },
        other => answered(claimable, closed(reaching, other).await),
    };
    Wiring::settled(connection(name), state)
}

/// Every service kept off the household among `fillers`: each part claimed against an
/// account outside the house, one of `installed`'s, that `baseline` does not record
/// lemonfiber holding, and the adapter handed its code, whether or not that adapter can be
/// asked over `owner.claim` now.
pub(crate) fn kept_off(
    fillers: &Fillers,
    installed: &[Installed],
    baseline: &Baseline,
) -> BTreeSet<String> {
    fillers
        .services()
        .filter(|speaker| Coded::of(installed, speaker).is_some())
        .flat_map(|speaker| {
            let part = fillers.fronted_by(speaker).unwrap_or(speaker);
            let held = ours(baseline, &part.id, speaker.installed_at);
            [part.id.clone(), speaker.id.clone()]
                .into_iter()
                .filter(move |_| !held)
        })
        .collect()
}

/// Whether `filler`, among `fillers`, or the part it fronts is `kept_off` the household.
pub(crate) fn off(fillers: &Fillers, filler: &Filler, kept_off: &BTreeSet<String>) -> bool {
    std::iter::once(filler)
        .chain(fillers.fronted_by(filler))
        .any(|one| kept_off.contains(&one.id))
}

/// [`kept_off`] for the stack as it stands: the plugins the register holds, and the
/// baseline the last seed left, an absent or unreadable one recording nothing held.
pub(crate) fn kept_off_here(ctx: &Ctx, fillers: &Fillers) -> BTreeSet<String> {
    let register =
        crate::app::plugins::read(ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    let (baseline, _) = super::load_baseline(ctx).starting();
    kept_off(fillers, register.installed(), &baseline)
}

/// Claim `part`, found open, with its `coded` codes: each held, or asked of the operator,
/// and removed once the claim answers. Where none is given, or a code cannot be read, said
/// as exposed, and stopped again where what reaches it stops a part left open.
async fn claimed_with(
    ctx: &Ctx,
    claimable: Claimable<'_>,
    reaching: Reaching<'_>,
    coded: &Coded<'_>,
) -> Wiring {
    let name = claimable.part.name.as_str();
    let state = match coded.lapse(ctx).and_then(|()| coded.entered(ctx)) {
        Err(detail) => {
            stopped_or(
                reaching,
                &detail,
                State::Failed {
                    detail: detail.clone(),
                },
            )
            .await
        }
        Ok(false) => {
            let reason = coded.unentered(name);
            let skipped = State::Skipped {
                reason: reason.clone(),
            };
            let state = stopped_or(reaching, &reason, skipped).await;
            let mut wiring = Wiring::settled(connection(name), state);
            wiring.escalate(
                opened(name),
                "run lemonfiber seed at a keyboard with the code at hand".to_owned(),
            );
            return wiring;
        }
        Ok(true) => {
            let (taken, owner) = claimed_answering(reaching).await;
            match (taken || owner.is_ok()).then(|| coded.removed(ctx)) {
                Some(Err(detail)) => State::Failed { detail },
                _ => answered(claimable, owner),
            }
        }
    };
    Wiring::settled(connection(name), state)
}

/// `kept`, how a part found open stands, where what reaches it leaves one so running;
/// otherwise the part stopped again as `why` says, and the stop said.
async fn stopped_or(reaching: Reaching<'_>, why: &str, kept: State) -> State {
    reaching
        .restarts
        .stopped_again(why)
        .await
        .map_or(kept, |stopped| crate::seed::unreached(&stopped))
}

/// How a part stands where `owner` is who holds it after lemonfiber claimed it.
fn answered(claimable: Claimable<'_>, owner: Result<Owner, Failure>) -> State {
    let (name, secrets) = (&claimable.part.name, claimable.speaker.upstream_settings());
    match owner {
        Ok(Owner::Theirs) => State::Refused {
            reason: refusal(name, &secrets),
        },
        Ok(owner) => {
            unclaimed(name, owner, &secrets).map_or(State::Wired, |detail| State::Failed { detail })
        }
        Err(failure) => crate::seed::unreached(&failure),
    }
}

/// Why `name`, which `owner` holds once lemonfiber claimed it, is not lemonfiber's, naming
/// the settings of the `secrets` it holds for it; nothing where it is.
pub(crate) fn unclaimed(name: &str, owner: Owner, secrets: &[String]) -> Option<String> {
    match owner {
        Owner::Ours => None,
        Owner::Open => Some(format!(
            "{name} was claimed and answers that anybody may still take it"
        )),
        Owner::Settling => Some(format!(
            "{name} was still taking up its claim after {} seconds",
            crate::patience::RESTART.longest().as_secs()
        )),
        Owner::Theirs => Some(refusal(name, secrets)),
    }
}

/// A part lemonfiber claimed that anybody may take again, saying what stopping it again
/// came to where `closed` says it was stopped.
fn drifted(name: &str, closed: Result<Owner, Failure>) -> Wiring {
    let mut wiring = Wiring::settled(connection(name), State::Drifted);
    let breakage = match closed {
        Err(Failure::Refused { detail, .. }) => detail,
        _ => opened(name),
    };
    wiring.escalate(breakage, "run lemonfiber reset to claim it back".to_owned());
    wiring
}

/// What a part nobody holds exposes, in the operator's terms.
pub(crate) fn opened(name: &str) -> String {
    format!("nobody holds {name}, so whoever reaches it first can take it")
}

/// A part speaking `owner.claim` that cannot be asked over it.
fn unasked(name: &str) -> State {
    State::Failed {
        detail: not_known(name),
    }
}

/// Why who holds the part called `name` is not known, where it cannot be asked over
/// `owner.claim`.
fn not_known(name: &str) -> String {
    format!(
        "{name} speaks {} and could not be asked over it, so who holds it is not known",
        lemonfiber_contract::spoken(claim::CAPABILITY, claim::MAJOR)
    )
}

/// Why lemonfiber leaves `name`, which somebody else holds, as it is, naming the settings
/// of the secrets it holds for it.
pub(crate) fn refusal(name: &str, secrets: &[String]) -> String {
    let secrets = match secrets {
        [] => "the secret its plugin minted".to_owned(),
        [one] => format!("the secret {one}"),
        many => format!("the secrets {}", many.join(", ")),
    };
    format!(
        "{name} is held by somebody whose credential is not {secrets}, which lemonfiber holds \
         for it, and lemonfiber does not take it from them. If that was not you, someone else \
         on your network claimed it first: reset {name}'s configuration and run lemonfiber \
         seed to claim it."
    )
}
