//! The outside watcher, held to the monitors the stack owes it: one for every critical
//! service, every household entry point and every hosted job, each under lemonfiber's own
//! tag, and none for what is gone.

use std::collections::{BTreeMap, BTreeSet};

use super::Watched;
use crate::app::ctx::AskedBy;
use crate::app::here::Here;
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
    crate::app::watcher::filled_by(fillers)?;
    let here = match crate::app::here::here(ctx, stack).await {
        Ok(here) => here,
        Err(problem) => {
            return Some(vec![settled(State::Skipped {
                reason: problem.summary,
            })])
        }
    };
    let stack = here.narrowing(stack.clone());
    let should = wanted(ctx, &stack.services, &stack.installed, &stack.addressed).await;
    let held = kept::held(ctx);
    let Some(watcher) = crate::app::watcher::asked(ctx, fillers).await else {
        return unasked(&here, &held, &should).map(|wiring| vec![wiring]);
    };
    let monitors = match watcher.monitors().await {
        Ok(monitors) => monitors,
        Err(failure) => return Some(vec![settled(crate::seed::unreached(&failure))]),
    };
    let surplus = gone(&held, &monitors, &should);
    let withheld = withheld(ctx, &here).filter(|_| !surplus.is_empty());
    let gone = if withheld.is_some() {
        BTreeSet::new()
    } else {
        surplus
    };
    let kept_back =
        withheld.map(|why| Wiring::settled(SURPLUS.to_owned(), State::Skipped { reason: why }));
    let going: Vec<String> = gone
        .iter()
        .filter(|tag| watched_under(&held, &monitors, tag))
        .cloned()
        .collect();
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
        let mut wirings = vec![would];
        wirings.extend(taken_back(&going, &State::WouldTakeBack));
        wirings.extend(kept_back);
        wirings.extend(strays(&monitors, &held));
        return Some(wirings);
    }
    let came = match told(watcher.as_ref(), &should, &gone).await {
        Ok(came) => came,
        Err(failure) => return Some(vec![settled(crate::seed::unreached(&failure))]),
    };
    let asked = came.len();
    let (record, failed, changed) = recorded(&held, &monitors, &should, came);
    kept::keep(ctx, &record);
    let went: Vec<String> = going
        .into_iter()
        .filter(|tag| !failed.iter().any(|(refused, _)| refused == tag))
        .collect();
    let came = settled(if failed.is_empty() {
        if changed {
            State::Wired
        } else {
            State::AlreadyWired
        }
    } else {
        unprovisioned(&failed, asked)
    });
    let mut wirings = vec![came];
    wirings.extend(taken_back(&went, &State::TakenBack));
    wirings.extend(kept_back);
    wirings.extend(strays(&monitors, &record));
    Some(wirings)
}

/// What is said where the watcher cannot be asked: that the engine's silence keeps every
/// monitor `held` records of what `should` does not name, where it does.
fn unasked(here: &Here, held: &Kept, should: &[Wanted]) -> Option<Wiring> {
    let why = here.unread.as_ref()?;
    let kept_back = !gone(held, &[], should).is_empty();
    kept_back.then(|| {
        Wiring::settled(
            SURPLUS.to_owned(),
            State::Skipped {
                reason: unlisted(why),
            },
        )
    })
}

/// What the report calls the monitors of what is not in the stack here.
const SURPLUS: &str = "The outside watcher's monitors of what is not in the stack here";

/// Why no monitor is taken away now, where none may be: nobody asked for this start, the
/// engine cannot say which containers there are, or the forms last started have not come up
/// whole for somebody who started them.
fn withheld(ctx: &Ctx, here: &Here) -> Option<String> {
    if ctx.asked_by == AskedBy::Nobody {
        return Some(BY_ITSELF.to_owned());
    }
    if let Some(why) = &here.unread {
        return Some(unlisted(why));
    }
    let returning = crate::autostart::run::load(ctx);
    (!returning.stands()).then(|| unsettled(returning.short()))
}

/// Why no monitor is taken away where the engine, for `why`, listed no containers.
fn unlisted(why: &str) -> String {
    format!("none is taken away, because Docker could not say which containers there are: {why}")
}

/// Why no monitor is taken away by a start nobody asked for.
const BY_ITSELF: &str = "none was taken away, because this start was made as the machine came \
                         back";

/// Why no monitor is taken away while the forms last started have not come up whole, naming
/// each service of `short` that did not come up.
fn unsettled(short: &[String]) -> String {
    let holding = if short.is_empty() {
        String::new()
    } else {
        format!(": {} did not come up", short.join(", "))
    };
    format!(
        "none was taken away, because the forms last started have not come up whole since \
         somebody started them{holding}. The next start or switch that comes up whole takes \
         them away, with their history"
    )
}

/// Whether the watcher holds a monitor of `tag`, by its own word or by the record.
fn watched_under(held: &Kept, monitors: &[Monitor], tag: &str) -> bool {
    monitors.iter().any(|monitor| {
        monitor.tag.as_deref() == Some(tag)
            || held.made.get(tag).is_some_and(|made| made.id == monitor.id)
    })
}

/// Each monitor of `tags`, resting in `state`, its history with it.
fn taken_back<'a>(tags: &'a [String], state: &'a State) -> impl Iterator<Item = Wiring> + 'a {
    tags.iter()
        .map(|tag| Wiring::settled(format!("{TAKEN}{}{HISTORY}", called(tag)), state.clone()))
}

/// What begins the name of a monitor that is taken away.
const TAKEN: &str = "The outside watcher's monitor of ";

/// What ends the name of a monitor that is taken away.
const HISTORY: &str = ", with its history, which cannot be brought back";

/// Every monitor of `monitors` named as lemonfiber names one that carries no tag of
/// lemonfiber's and is none `held` holds. It may be the operator's own, so it is named and
/// left alone.
fn strays(monitors: &[Monitor], held: &Kept) -> Vec<Wiring> {
    monitors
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
        })
        .collect()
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
    watcher: &dyn Monitoring,
    should: &[Wanted],
    gone: &BTreeSet<String>,
) -> Result<BTreeMap<String, Came>, Failure> {
    let provisions: Vec<Provision> = should.iter().map(|one| one.provision.clone()).collect();
    let retire: Vec<String> = gone.iter().cloned().collect();
    let answered = match watcher.provision_all(&provisions, &retire).await {
        Err(Failure::Unsupported { .. }) => {
            return Ok(one_at_a_time(watcher, &provisions, &retire).await)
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
    watcher: &dyn Monitoring,
    provisions: &[Provision],
    retire: &[String],
) -> BTreeMap<String, Came> {
    let mut came = BTreeMap::new();
    for provision in provisions {
        let answered = watcher.provision(provision).await.map(Some);
        came.insert(provision.tag.clone(), answered);
    }
    for tag in retire {
        let answered = watcher.retire(tag).await.map(|()| None);
        came.insert(tag.clone(), answered);
    }
    came
}

/// The record `came` leaves of what was asked, each monitor that is not as asked with why,
/// in the order of their tags, and whether anything changed.
///
/// A monitor that could not be provisioned or retired keeps what the record held of it,
/// so the pairing it had is not lost to one refusal, and so does one that was not asked.
fn recorded(
    held: &Kept,
    monitors: &[Monitor],
    should: &[Wanted],
    came: BTreeMap<String, Came>,
) -> (Kept, Vec<(String, Failure)>, bool) {
    let mut record = Kept {
        made: held
            .made
            .iter()
            .filter(|(tag, _)| !came.contains_key(*tag))
            .map(|(tag, made)| (tag.clone(), made.clone()))
            .collect(),
    };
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
    let (stack, fillers) = super::watched(ctx)?;
    said_of(&seed_watcher(ctx, &stack, &fillers).await)
}

/// What a start of `forms` that stops each service of `stopping` would take from the outside
/// watcher, as its rehearsal and its question say it: nothing where it would take nothing or
/// nothing fills `status.watch`. A watcher that does not answer is judged by the record of
/// the monitors it was given.
pub(crate) async fn unwatching(ctx: &Ctx, forms: &[String], stopping: &[String]) -> Option<String> {
    let (stack, fillers) = super::watched(ctx)?;
    crate::app::watcher::filled_by(&fillers)?;
    let here = crate::app::here::coming(ctx, &stack, (forms, stopping))
        .await
        .ok()?;
    let stack = here.narrowing(stack);
    let should = wanted(ctx, &stack.services, &stack.installed, &stack.addressed).await;
    let held = kept::held(ctx);
    let monitors = match crate::app::watcher::asked(ctx, &fillers).await {
        Some(watcher) => watcher.monitors().await.ok(),
        None => None,
    };
    let going: Vec<String> = gone(&held, monitors.as_deref().unwrap_or_default(), &should)
        .into_iter()
        .filter(|tag| {
            monitors
                .as_deref()
                .is_none_or(|monitors| watched_under(&held, monitors, tag))
        })
        .collect();
    if going.is_empty() {
        return None;
    }
    if let Some(why) = here.unread.as_ref() {
        return Some(format!("{SURPLUS}: {}", unlisted(why)));
    }
    said_of(&taken_back(&going, &State::WouldTakeBack).collect::<Vec<_>>())
}

/// What a pass that came to `wirings` is said as, where any of it is worth saying: how the
/// monitors stand, each taken away or that would be, and why any was kept back.
pub(super) fn said_of(wirings: &[Wiring]) -> Option<String> {
    let named = |state: &State| {
        let names: Vec<&str> = wirings
            .iter()
            .filter(|wiring| &wiring.state == state)
            .filter_map(|wiring| wiring.connection.strip_prefix(TAKEN))
            .filter_map(|name| name.strip_suffix(HISTORY))
            .collect();
        names.join(", ")
    };
    let mut said: Vec<String> = wirings
        .iter()
        .find(|wiring| wiring.connection == CONNECTION)
        .and_then(|wiring| sentence(&wiring.state))
        .into_iter()
        .collect();
    let went = named(&State::TakenBack);
    if !went.is_empty() {
        said.push(format!(
            "Taken away from it, with their history, which cannot be brought back: {went}"
        ));
    }
    let would = named(&State::WouldTakeBack);
    if !would.is_empty() {
        said.push(format!(
            "The outside watcher would lose its monitors of these, with their history, which \
             cannot be brought back: {would}"
        ));
    }
    said.extend(wirings.iter().find_map(|wiring| match &wiring.state {
        State::Skipped { reason } if wiring.connection == SURPLUS => {
            Some(format!("{SURPLUS}: {reason}"))
        }
        _ => None,
    }));
    (!said.is_empty()).then(|| said.join(". "))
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
                           household entry point and hosted job in the stack here";

/// What a start says where the watcher could not be given them.
const UNPROVISIONED: &str = "The outside watcher's monitors could not all be provisioned";

/// This connection, resting in `state`.
fn settled(state: State) -> Wiring {
    Wiring::settled(CONNECTION.to_owned(), state)
}
