//! The outside watcher, held to the monitors the stack owes it: one for every critical
//! service, every household entry point and every hosted job, each under lemonfiber's own
//! tag, and none for what is gone.

use std::collections::{BTreeMap, BTreeSet};

use super::Watched;
use crate::app::watcher::covering::{wanted, Wanted};
use crate::app::watcher::kept::{self, Kept, Made};
use crate::app::Ctx;
use crate::ports::service::{
    Covers, Failure, Monitor, Monitoring, Provision, Provisioned, Settling, ToldMonitor,
};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What the report calls this connection.
pub(super) const CONNECTION: &str = "The outside watcher's monitors";

/// Hold the watcher, as `fillers` settle who fills `status.watch`, to the monitors the
/// `stack`'s services, plugins and this machine's hosted jobs owe it, each at its address
/// among them all: nothing where nothing fills `status.watch`. That connection comes
/// first, and each monitor that looks like lemonfiber's and is not after it.
pub(super) async fn seed_watcher(ctx: &Ctx, stack: &Watched, fillers: &Fillers) -> Vec<Wiring> {
    watched(ctx, stack, fillers).await.unwrap_or_default()
}

/// [`seed_watcher`], or nothing where nothing fills `status.watch`.
async fn watched(ctx: &Ctx, stack: &Watched, fillers: &Fillers) -> Option<Vec<Wiring>> {
    let watcher = crate::app::watcher::asked(ctx, fillers).await?;
    let should = wanted(ctx, &stack.services, &stack.installed, &stack.addressed).await;
    let held = kept::held(ctx);
    let monitors = match watcher.monitors().await {
        Ok(monitors) => monitors,
        Err(failure) => return Some(vec![settled(crate::seed::unreached(&failure))]),
    };
    let gone = gone(&held, &monitors, &should);
    if ctx.dry_run {
        let same = gone.is_empty() && should.iter().all(|one| standing(&held, &monitors, one));
        let would = settled(if same {
            State::AlreadyWired
        } else {
            State::WouldWire {
                yours: Some(said(held.made.len())),
                ours: Some(said(should.len())),
            }
        });
        return Some(beside_strays(would, &monitors, &held));
    }
    let came = match told(ctx, watcher.as_ref(), &should, &gone).await {
        Ok(came) => came,
        Err(failure) => return Some(vec![settled(crate::seed::unreached(&failure))]),
    };
    let asked = came.len();
    let (record, failed, changed) = recorded(&held, &monitors, &should, came);
    kept::keep(ctx, &record);
    let came = settled(if failed.is_empty() {
        if changed {
            State::Wired
        } else {
            State::AlreadyWired
        }
    } else {
        unprovisioned(&failed, asked)
    });
    Some(beside_strays(came, &monitors, &record))
}

/// `wiring`, and beside it every monitor of `monitors` named as lemonfiber names one that
/// carries no tag of lemonfiber's and is none `held` holds. It may be the operator's own,
/// so it is named and left alone.
fn beside_strays(wiring: Wiring, monitors: &[Monitor], held: &Kept) -> Vec<Wiring> {
    let strays = monitors
        .iter()
        .filter(|one| one.tag.is_none() && Covers::read(&one.name).is_some())
        .filter(|one| held.made.values().all(|made| made.id != one.id))
        .map(|one| {
            Wiring::settled(
                format!("The monitor {} in the outside watcher", one.name),
                State::Unmatched {
                    reason: STRAY.to_owned(),
                },
            )
        });
    std::iter::once(wiring).chain(strays).collect()
}

/// Why a monitor that looks like lemonfiber's is left alone, and what to do about it.
const STRAY: &str = "it is named as lemonfiber names its own and does not carry \
                     lemonfiber's tag, so it is left alone. Remove it in the watcher, or \
                     give it another name if it is yours";

/// What telling the watcher of one monitor came to: it as the watcher holds it, or that no
/// monitor holds its tag.
type Came = Result<Option<Provisioned>, Failure>;

/// Tell `watcher` to hold every monitor `should` names and none under a tag `gone` names,
/// all at once, or one at a time where it takes them no other way: what each came to, by
/// its tag.
///
/// # Errors
///
/// Where the watcher took none of them told at once.
async fn told(
    ctx: &Ctx,
    watcher: &dyn Monitoring,
    should: &[Wanted],
    gone: &BTreeSet<String>,
) -> Result<BTreeMap<String, Came>, Failure> {
    let provisions: Vec<Provision> = should.iter().map(|one| one.provision.clone()).collect();
    let retire: Vec<String> = gone.iter().cloned().collect();
    let answered = match ctx.step(watcher.provision_all(&provisions, &retire)).await {
        Err(Failure::Unsupported { .. }) => {
            return Ok(one_at_a_time(ctx, watcher, &provisions, &retire).await)
        }
        answered => answered?,
    };
    let mut answered: BTreeMap<String, Settling> = answered
        .into_iter()
        .map(|ToldMonitor { tag, came_to }| (tag, came_to))
        .collect();
    let held = provisions
        .into_iter()
        .map(|provision| (provision.tag, true))
        .chain(retire.into_iter().map(|tag| (tag, false)));
    Ok(held
        .map(|(tag, held)| {
            let came = match answered.remove(&tag) {
                Some(Settling::Held(provisioned)) if held => Ok(Some(provisioned)),
                Some(Settling::Gone) if !held => Ok(None),
                Some(Settling::Unread { why } | Settling::Refused { why }) => Err(refused(why)),
                _ => Err(refused(UNSAID.to_owned())),
            };
            (tag, came)
        })
        .collect())
}

/// What is said of a monitor the watcher answered nothing of that was asked.
const UNSAID: &str = "the watcher did not say what came of it";

/// The watcher not holding a monitor as asked, for `why`.
fn refused(why: String) -> Failure {
    Failure::Refused {
        service: CONNECTION.to_owned(),
        detail: why,
    }
}

/// [`told`], as a watcher that takes one monitor a call is told.
async fn one_at_a_time(
    ctx: &Ctx,
    watcher: &dyn Monitoring,
    provisions: &[Provision],
    retire: &[String],
) -> BTreeMap<String, Came> {
    let mut came = BTreeMap::new();
    for provision in provisions {
        let answered = ctx.step(watcher.provision(provision)).await.map(Some);
        came.insert(provision.tag.clone(), answered);
    }
    for tag in retire {
        let answered = ctx.step(watcher.retire(tag)).await.map(|()| None);
        came.insert(tag.clone(), answered);
    }
    came
}

/// The record `came` leaves of what was asked, each monitor that is not as asked with why,
/// in the order of their tags, and whether anything changed.
///
/// A monitor that could not be provisioned or retired keeps what the record held of it,
/// so the pairing it had is not lost to one refusal.
fn recorded(
    held: &Kept,
    monitors: &[Monitor],
    should: &[Wanted],
    came: BTreeMap<String, Came>,
) -> (Kept, Vec<(String, Failure)>, bool) {
    let mut record = Kept::default();
    let mut failed = Vec::new();
    let mut changed = false;
    for (tag, came) in came {
        let wanted = should.iter().find(|one| one.covers.tag() == tag);
        match (came, wanted) {
            (Ok(Some(answered)), Some(one)) => {
                let made = Made::provisioned(one, answered);
                changed |= !standing(held, monitors, one) || held.made.get(&tag) != Some(&made);
                record.made.insert(tag, made);
            }
            (Ok(_), _) => changed = true,
            (Err(failure), _) => {
                if let Some(made) = held.made.get(&tag) {
                    record.made.insert(tag.clone(), made.clone());
                }
                failed.push((tag, failure));
            }
        }
    }
    (record, failed, changed)
}

/// Where the connection rests with each monitor of `failed`, of all that were `asked`, not
/// as asked: each named with why, or the one reason where the watcher answered of none.
fn unprovisioned(failed: &[(String, Failure)], asked: usize) -> State {
    let answered = |failure: &Failure| {
        matches!(
            failure,
            Failure::Refused { .. } | Failure::Disallowed { .. }
        )
    };
    let none_answered =
        failed.len() == asked && !failed.iter().any(|(_, failure)| answered(failure));
    if let Some((_, failure)) = failed.first().filter(|_| none_answered) {
        return crate::seed::unreached(failure);
    }
    let named = failed.iter().map(|(tag, failure)| {
        let why = match failure {
            Failure::Refused { detail, .. } | Failure::Disallowed { detail, .. } => detail.clone(),
            unanswered => unanswered.to_string(),
        };
        format!("{}: {why}", called(tag))
    });
    State::Failed {
        detail: named.collect::<Vec<_>>().join("; "),
    }
}

/// What the monitor holding `tag` covers, in words.
fn called(tag: &str) -> String {
    match Covers::read(tag) {
        Some(Covers::Service(id)) => id,
        Some(Covers::EntryPoint(id)) => format!("the household's way in to {id}"),
        Some(Covers::Job(id)) => format!("the job {id}"),
        None => tag.to_owned(),
    }
}

/// Every tag lemonfiber gave a monitor, by its record or as the watcher holds it, that
/// covers nothing the stack still owes a monitor.
fn gone(held: &Kept, monitors: &[Monitor], should: &[Wanted]) -> BTreeSet<String> {
    let owed: BTreeSet<String> = should.iter().map(|one| one.covers.tag()).collect();
    held.made
        .keys()
        .cloned()
        .chain(
            monitors
                .iter()
                .filter_map(|monitor| monitor.tag.clone())
                .filter(|tag| Covers::read(tag).is_some()),
        )
        .filter(|tag| !owed.contains(tag))
        .collect()
}

/// Whether the watcher already holds `one` as it was last provisioned.
fn standing(held: &Kept, monitors: &[Monitor], one: &Wanted) -> bool {
    held.made.get(&one.covers.tag()).is_some_and(|made| {
        made.asked == one.provision && monitors.iter().any(|monitor| monitor.id == made.id)
    })
}

/// Monitors, by how many.
fn said(count: usize) -> String {
    format!("{count} monitor{}", crate::plural::s(count))
}

/// Provision the watcher again, as a change to what it is made from owes it, as a seed
/// pass does it, and say how that came out: nothing where the stack or the record of what
/// is installed cannot be read, or nothing fills `status.watch`.
pub(crate) async fn remonitor(ctx: &Ctx) -> Option<State> {
    let (stack, fillers) = super::watched(ctx)?;
    let wirings = seed_watcher(ctx, &stack, &fillers).await;
    wirings.into_iter().next().map(|wiring| wiring.state)
}

/// [`remonitor`], as a start says it: where the watcher was given monitors, or could not be,
/// and nothing where it already held them or nothing fills `status.watch`.
pub(crate) async fn remonitored(ctx: &Ctx) -> Option<String> {
    remonitor(ctx).await.as_ref().and_then(sentence)
}

/// What a pass resting in `state` is said as, where it is worth saying.
pub(super) fn sentence(state: &State) -> Option<String> {
    match state {
        State::Wired => Some(PROVISIONED.to_owned()),
        State::Failed { detail: why }
        | State::Skipped { reason: why }
        | State::Unmatched { reason: why } => Some(format!("{UNPROVISIONED}: {why}")),
        _ => None,
    }
}

/// What a start says where the watcher was given its monitors.
const PROVISIONED: &str = "The outside watcher holds a monitor for every critical service, \
                           household entry point and hosted job, and none for what is gone";

/// What a start says where the watcher could not be given them.
const UNPROVISIONED: &str = "The outside watcher's monitors could not all be provisioned";

/// This connection, resting in `state`.
fn settled(state: State) -> Wiring {
    Wiring::settled(CONNECTION.to_owned(), state)
}
