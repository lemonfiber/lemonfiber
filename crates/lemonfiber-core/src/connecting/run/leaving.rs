//! Leaving the server that is connected: what lemonfiber made there is listed first, and taken
//! out once the operator agreed, the people they named before the keys and lemonfiber's own
//! account last, since everything before it is done as that account. What could not be taken
//! out is named, and so is what lemonfiber began to make and never learned the outcome of.
//!
//! That it is being left is written down before anything is taken out, so a run cut off is
//! finished by the next. A server that does not answer is left as it is, unless the operator
//! says to forget the connection, which ends it whatever is there still. The request service
//! then knows the people of a server that is gone, so it starts over, under the rules it does
//! under as one is connected.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::server::connect;

use super::returning::left;
use super::{changed, none, read, standing, standing_now, starting_over, Candidate};
use crate::app::targets::connected::{recorded, Account, Connected, StartingOver};
use crate::app::{Ctx, Leaving};
use crate::connecting::refusing;
use crate::error::Problem;
use crate::model::{
    ConnectionLeaving, ConnectionLeft, ConnectionPerson, ConnectionReport, ConnectionStanding,
};
use crate::ports::service::{Connecting as _, Failure};
use crate::uninstall::Outside;

/// Leave the connected server as `asked`.
pub(super) async fn disconnected(
    ctx: &Ctx,
    asked: &Leaving,
) -> Result<ConnectionReport, Box<Problem>> {
    let Some(connected) = standing_now(ctx)? else {
        return Err(Box::new(refusing::none_connected()));
    };
    let candidate = Candidate::here(ctx)?;
    let Some(account) = connected.account.clone() else {
        return given_up(ctx, &candidate, &connected, asked).await;
    };
    let going = going(&connected, asked)?;
    let adapter = there(ctx, &candidate, &connected).await;
    if adapter.is_none() && !asked.forget {
        return Err(Box::new(refusing::not_answering_to_leave(
            &connected.server.name,
            &made_there(&connected, &account),
        )));
    }
    let over = Box::pin(starting_over::used_there(ctx, &connected)).await?;
    let leaving = ConnectionLeaving {
        account: Some(account.name.clone()),
        keys: connected.keys.iter().map(|key| key.app.clone()).collect(),
        people: connected
            .people
            .iter()
            .map(|one| ConnectionPerson {
                name: one.name.clone(),
                stays: adapter.is_none() || !going.contains(&one.id),
            })
            .collect(),
        forgets: adapter.is_none(),
        left: unsure(&connected),
    };
    let offer = offer(&connected, &leaving, asked.forget, over.as_ref());
    if !answered(ctx, asked, &offer, over.as_ref())? {
        return Ok(ConnectionReport {
            standing: ConnectionStanding::Leaving,
            makes: Vec::new(),
            starts_over: over.map(|over| over.name),
            agreement: Some(offer),
            leaving: Some(leaving),
            ..standing(&connected)
        });
    }
    if let Some(over) = &over {
        Box::pin(starting_over::backed_up(ctx, over)).await?;
    }
    begun(ctx, &connected, &going, over.as_ref()).await?;
    let there_still = match adapter {
        None => all_of_it(&connected, &account),
        Some(adapter) => taken_out(ctx, &candidate, &adapter).await?,
    };
    finished(ctx, &candidate, (leaving, there_still), asked.forget).await
}

/// Whether the operator agreed to `offer`, and apart from it to `over` starting over.
///
/// # Errors
///
/// Where they answered another offer, or agreed to one of the two and not to the other.
fn answered(
    ctx: &Ctx,
    asked: &Leaving,
    offer: &str,
    over: Option<&StartingOver>,
) -> Result<bool, Box<Problem>> {
    let answered = asked.agreement.as_deref();
    if answered.is_some_and(|name| name != offer) {
        return Err(Box::new(refusing::offer_moved(offer)));
    }
    if answered.is_some() || asked.agree_start_over {
        starting_over::agreed(over, asked.agree_start_over)?;
    }
    Ok(answered.is_some() && !ctx.dry_run)
}

/// Leave a server that never let lemonfiber in, once the operator agreed that the stack goes
/// back to the one lemonfiber runs. The request service still knows the people of that one, and
/// an account lemonfiber asked for there and never heard of is named.
async fn given_up(
    ctx: &Ctx,
    candidate: &Candidate,
    connected: &Connected,
    asked: &Leaving,
) -> Result<ConnectionReport, Box<Problem>> {
    let leaving = ConnectionLeaving {
        account: None,
        keys: Vec::new(),
        people: Vec::new(),
        forgets: false,
        left: unsure(connected),
    };
    let offer = offer(connected, &leaving, false, None);
    if !answered(ctx, asked, &offer, None)? {
        return Ok(ConnectionReport {
            standing: ConnectionStanding::Leaving,
            makes: Vec::new(),
            agreement: Some(offer),
            leaving: Some(leaving),
            ..standing(connected)
        });
    }
    ended(ctx, candidate).await?;
    Ok(ConnectionReport {
        leaving: Some(leaving),
        ..none()
    })
}

/// Finish leaving the server where a run before this one began to and was cut off.
///
/// # Errors
///
/// Why it could not be finished, which leaves it begun: nothing is to be made there anew.
pub(crate) async fn resumed(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let begun = recorded(ctx)?
        .filter(|connected| connected.returning || connected.leaving.is_some())
        .filter(|_| !ctx.dry_run);
    let Some(connected) = begun else {
        return Ok(());
    };
    let candidate = Candidate::here(ctx)?;
    if connected.returning {
        return left(ctx, &candidate).await;
    }
    if let Some(adapter) = there(ctx, &candidate, &connected).await {
        if taken_out(ctx, &candidate, &adapter).await?.is_empty() {
            return ended(ctx, &candidate).await;
        }
    }
    let there_still = connected
        .account
        .as_ref()
        .map_or_else(Vec::new, |account| made_there(&connected, account));
    Err(Box::new(refusing::not_answering_to_leave(
        &connected.server.name,
        &there_still,
    )))
}

/// The ids of the people `asked` names, each somebody lemonfiber made an account for.
fn going(connected: &Connected, asked: &Leaving) -> Result<Vec<String>, Box<Problem>> {
    asked
        .remove
        .iter()
        .map(|name| {
            connected
                .people
                .iter()
                .find(|one| one.name.to_lowercase() == name.trim().to_lowercase())
                .map(|one| one.id.clone())
                .ok_or_else(|| Box::new(refusing::not_made_for(name)))
        })
        .collect()
}

/// The filler, where the server `connected` names is the one that answers it.
async fn there(
    ctx: &Ctx,
    candidate: &Candidate,
    connected: &Connected,
) -> Option<connect::Adapter> {
    let adapter = candidate.asked(ctx).await.ok()?;
    let answering = adapter.who().await.ok()?;
    (answering.id == connected.server.id).then_some(adapter)
}

/// The name of the offer to leave `connected` as `leaving` says, `forget` being whether the
/// connection ends with something there still, and `over` the request service that starts over.
fn offer(
    connected: &Connected,
    leaving: &ConnectionLeaving,
    forget: bool,
    over: Option<&StartingOver>,
) -> String {
    let mut words = vec![
        connected.server.id.as_str(),
        leaving.account.as_deref().unwrap_or_default(),
        if leaving.forgets { "silent" } else { "answers" },
        if forget { "forget" } else { "keep" },
        over.map_or("", |over| over.service.as_str()),
    ];
    words.extend(leaving.keys.iter().map(String::as_str));
    words.extend(leaving.left.iter().map(|one| one.what.as_str()));
    for person in &leaving.people {
        words.push(&person.name);
        words.push(if person.stays { "stays" } else { "goes" });
    }
    crate::agreement::sealed(&words)
}

/// Write down that the server is being left, the accounts of `going` with it, and that `over`
/// starts over once it is.
async fn begun(
    ctx: &Ctx,
    connected: &Connected,
    going: &[String],
    over: Option<&StartingOver>,
) -> Result<(), Box<Problem>> {
    if over.is_some() {
        starting_over::left(ctx, connected).await?;
    }
    changed(ctx, &mut |connected| {
        connected.leaving = Some(going.to_vec());
        if over.is_some() {
            connected.starting_over = over.cloned();
        }
    })
}

/// Take out what lemonfiber made there, as the record says it is being left, and answer
/// what is there still. lemonfiber's own account goes only once nothing else is left.
async fn taken_out(
    ctx: &Ctx,
    candidate: &Candidate,
    adapter: &connect::Adapter,
) -> Result<Vec<ConnectionLeft>, Box<Problem>> {
    let Some(connected) = recorded(ctx)? else {
        return Ok(Vec::new());
    };
    let going = connected.leaving.clone().unwrap_or_default();
    let mut there_still = without_people(ctx, candidate, &connected, &going).await;
    there_still.extend(without_keys(ctx, candidate, &connected).await);
    if let Some(account) = connected.account.filter(|_| there_still.is_empty()) {
        there_still.extend(without_own(ctx, adapter, &account, connected.own_going).await?);
    }
    Ok(there_still)
}

/// Remove lemonfiber's own `account`, and answer whether it is there still. One an earlier run
/// asked to be removed, as `asked_before` says, and that can sign in no more, is gone.
async fn without_own(
    ctx: &Ctx,
    adapter: &connect::Adapter,
    account: &Account,
    asked_before: bool,
) -> Result<Option<ConnectionLeft>, Box<Problem>> {
    changed(ctx, &mut |connected| connected.own_going = true)?;
    let failure = match adapter.leave(&account.id).await {
        Ok(()) => return Ok(None),
        Err(failure) => failure,
    };
    if matches!(failure, Failure::Unauthorised { .. }) {
        if asked_before {
            ctx.narrator.say(&taken_for_gone(&account.name)).await;
            return Ok(None);
        }
        changed(ctx, &mut |connected| connected.own_going = false)?;
    }
    Ok(Some(still(&account.name, &failure)))
}

/// What is said of lemonfiber's own account, called `name`, where its removal was asked for by
/// a run that was cut off.
fn taken_for_gone(name: &str) -> String {
    format!(
        "Your server was asked to remove lemonfiber's account {name} before, and lets it sign in \
         no more, so it is taken for removed"
    )
}

/// Remove the accounts of `going` that are there, and answer whose are there still.
async fn without_people(
    ctx: &Ctx,
    candidate: &Candidate,
    connected: &Connected,
    going: &[String],
) -> Vec<ConnectionLeft> {
    let leaving = connected
        .people
        .iter()
        .filter(|one| going.contains(&one.id));
    let leaving: Vec<&Account> = leaving.collect();
    if leaving.is_empty() {
        return Vec::new();
    }
    let Some(household) = candidate.server.identifying(ctx).await else {
        return leaving.iter().map(|one| unasked(&one.name)).collect();
    };
    let there = match household.household().await {
        Ok(there) => there,
        Err(failure) => {
            return leaving
                .iter()
                .map(|one| still(&one.name, &failure))
                .collect()
        }
    };
    let mut there_still = Vec::new();
    for one in leaving {
        if there.iter().any(|member| member.id == one.id) {
            if let Err(failure) = household.withdraw(&one.id).await {
                there_still.push(still(&one.name, &failure));
            }
        }
    }
    there_still
}

/// Revoke the keys lemonfiber made there, and answer which are there still.
async fn without_keys(
    ctx: &Ctx,
    candidate: &Candidate,
    connected: &Connected,
) -> Vec<ConnectionLeft> {
    if connected.keys.is_empty() {
        return Vec::new();
    }
    let Some(server) = candidate.server.administering(ctx).await else {
        return connected.keys.iter().map(|key| unasked(&key.app)).collect();
    };
    let ending = format!("-{}", connected.mark);
    let mut there_still = Vec::new();
    for key in &connected.keys {
        let app = key.app.strip_suffix(&ending).unwrap_or(&key.app);
        let revoked = match server.filed_as(app).await {
            Ok(held) => {
                let mut revoked = Ok(());
                for held in held {
                    revoked = revoked.and(server.revoke(&held).await);
                }
                revoked
            }
            Err(failure) => Err(failure),
        };
        if let Err(failure) = revoked {
            there_still.push(still(&key.app, &failure));
        }
    }
    there_still
}

/// `what`, there still since the server could not be asked to take it out.
fn unasked(what: &str) -> ConnectionLeft {
    ConnectionLeft {
        what: what.to_owned(),
        why: UNASKED.to_owned(),
    }
}

/// Each thing lemonfiber began to make there and never learned the outcome of.
fn unsure(connected: &Connected) -> Vec<ConnectionLeft> {
    connected
        .minting
        .iter()
        .chain(&connected.inviting)
        .chain(&connected.letting_in)
        .collect::<BTreeSet<&String>>()
        .into_iter()
        .map(|what| ConnectionLeft {
            what: what.clone(),
            why: UNSURE.to_owned(),
        })
        .collect()
}

/// `what`, there still for `failure`.
fn still(what: &str, failure: &Failure) -> ConnectionLeft {
    ConnectionLeft {
        what: what.to_owned(),
        why: failure.to_string(),
    }
}

/// The name of everything lemonfiber made there but people's accounts.
fn made_there(connected: &Connected, account: &Account) -> Vec<String> {
    std::iter::once(account.name.clone())
        .chain(connected.keys.iter().map(|key| key.app.clone()))
        .collect()
}

/// Everything lemonfiber made there, left because the server does not answer.
fn all_of_it(connected: &Connected, account: &Account) -> Vec<ConnectionLeft> {
    made_there(connected, account)
        .into_iter()
        .map(|what| ConnectionLeft {
            what,
            why: NOT_ANSWERING.to_owned(),
        })
        .collect()
}

/// Why something is there still where the server could not be asked to take it out.
const UNASKED: &str = "the server could not be asked to take it out";

/// Why something may be there that lemonfiber cannot take out.
const UNSURE: &str = "lemonfiber began to make it and never learned whether it was made. Look \
                      for it there, and remove it only if you did not make it yourself";

/// Why what lemonfiber made at a server that is forgotten is there still.
const NOT_ANSWERING: &str = "the server did not answer, so nothing was taken out of it";

/// The report of a server left with `there_still`, the connection forgotten where nothing is
/// or it is to be forgotten with it.
async fn finished(
    ctx: &Ctx,
    candidate: &Candidate,
    (leaving, there_still): (ConnectionLeaving, Vec<ConnectionLeft>),
    forget: bool,
) -> Result<ConnectionReport, Box<Problem>> {
    let forgotten = there_still.is_empty() || forget;
    let left = there_still.into_iter().chain(leaving.left).collect();
    let leaving = Some(ConnectionLeaving { left, ..leaving });
    if forgotten {
        ended(ctx, candidate).await?;
        return Ok(ConnectionReport {
            leaving,
            unwired: wired_again(ctx).await,
            ..none()
        });
    }
    Ok(ConnectionReport {
        standing: ConnectionStanding::Leaving,
        makes: Vec::new(),
        leaving,
        ..read(ctx)?
    })
}

/// Wire the stack to the server lemonfiber runs, and answer how many connections are left to be
/// made. What kept it from being wired at all is said, and counts as one.
async fn wired_again(ctx: &Ctx) -> usize {
    match Box::pin(crate::seed::run::seeded(ctx, false)).await {
        Ok(report) => report.outstanding().len(),
        Err(why) => {
            ctx.narrator.say(&why.summary).await;
            1
        }
    }
}

/// Keep the request service as it is where its start over for the connected server never began,
/// and put the server lemonfiber runs in that one's place.
async fn ended(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    if let Some(connected) = recorded(ctx)? {
        starting_over::left(ctx, &connected).await?;
    }
    left(ctx, candidate).await
}

/// What stays at the connected server where lemonfiber goes from this machine, which only
/// lemonfiber keeps a list of; nothing where none is connected.
pub(crate) fn left_behind(ctx: &Ctx) -> Option<Outside> {
    let what = match recorded(ctx) {
        Ok(None) => return None,
        Ok(Some(connected)) => said_to_stay(&connected),
        Err(_) => {
            "whatever lemonfiber made at your own media server, which can't be read here".to_owned()
        }
    };
    Some(Outside {
        what,
        why: "It is on a server lemonfiber does not run, and removing lemonfiber here changes nothing there. \
              The only list of it goes with lemonfiber's configuration."
            .to_owned(),
        by_hand: "Before you remove it here, run lemonfiber media-server disconnect, which takes it \
                  out. Afterwards, remove it at that server yourself"
            .to_owned(),
        found: true,
    })
}

/// What lemonfiber made at the server connected, which a restore of everything lemonfiber keeps
/// writes the only list of over; none where none is connected or the record cannot be read.
pub(crate) fn written_over(ctx: &Ctx) -> Option<Outside> {
    let connected = recorded(ctx).ok().flatten()?;
    Some(Outside {
        what: said_to_stay(&connected),
        why:
            "It is on a server lemonfiber does not run. The backup puts the list of it back as it \
              was then, so what was made there since is on no list any more, and none of it is \
              where the backup is from before that server was connected."
                .to_owned(),
        by_hand: "Where that is so, run lemonfiber media-server disconnect before you restore, \
                  which takes it out. Afterwards, remove it at that server yourself"
            .to_owned(),
        found: true,
    })
}

/// Everything lemonfiber made at `connected`, or may have, by name.
fn said_to_stay(connected: &Connected) -> String {
    let made = connected
        .account
        .as_ref()
        .map_or_else(Vec::new, |account| made_there(connected, account));
    let named: BTreeSet<String> = made
        .into_iter()
        .chain(connected.people.iter().map(|one| one.name.clone()))
        .chain(unsure(connected).into_iter().map(|one| one.what))
        .collect();
    let named: Vec<String> = named.into_iter().collect();
    let server = &connected.server.name;
    if named.is_empty() {
        format!("the connection to your own media server {server}, where nothing was made yet")
    } else {
        format!(
            "what lemonfiber made at your own media server {server}: {}",
            named.join(", ")
        )
    }
}

#[cfg(test)]
mod tests;
