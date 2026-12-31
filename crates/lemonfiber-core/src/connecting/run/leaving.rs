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

use lemonfiber_contract::capabilities::server::connect;

use super::letting_in::reachable;
use super::offering::until_ours_answers;
use super::returning::{left, left_as_seen};
use super::staying::{made_there, unsure};
use super::taking_out::{all_of_it, taken_out, Out};
use super::{changed, none, read, standing, standing_now, starting_over, Candidate};
use crate::app::targets::connected::{recorded, Connected, Reach, StartingOver};
use crate::app::{Ctx, Leaving};
use crate::connecting::refusing;
use crate::error::Problem;
use crate::model::{ConnectionLeaving, ConnectionPerson, ConnectionReport, ConnectionStanding};
use crate::ports::service::Connecting as _;

/// Leave the connected server as `asked`.
pub(super) async fn disconnected(
    ctx: &Ctx,
    asked: &Leaving,
) -> Result<ConnectionReport, Box<Problem>> {
    let half_done = recorded(ctx)?.filter(|one| {
        one.returning || (one.leaving.is_some() && !asked.forget && asked.remove.is_empty())
    });
    if let Some(half_done) = half_done {
        return Box::pin(finishing(ctx, &half_done, asked)).await;
    }
    let connected = standing_now(ctx)?;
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
            meanwhile: Some(until_ours_answers()),
            agreement: Some(offer),
            leaving: Some(leaving),
            ..standing(&connected)
        });
    }
    if let Some(over) = &over {
        Box::pin(starting_over::backed_up(ctx, over)).await?;
    }
    let going = if adapter.is_none() { Vec::new() } else { going };
    begun(ctx, &connected, &going, over.as_ref()).await?;
    let out = match adapter {
        None => Out {
            there_still: all_of_it(&connected, &account),
            taken_for_gone: None,
        },
        Some(adapter) => taken_out(ctx, &candidate, &adapter).await?,
    };
    finished(ctx, &candidate, (leaving, out), asked.forget).await
}

/// Finish leaving the server of `begun`, which a run before this one began to and did not end,
/// once the operator agreed to that.
async fn finishing(
    ctx: &Ctx,
    begun: &Connected,
    asked: &Leaving,
) -> Result<ConnectionReport, Box<Problem>> {
    let as_far = if begun.returning {
        "returning"
    } else {
        "half left"
    };
    let offer = crate::agreement::sealed(&[&begun.server.id, as_far]);
    if !answered(ctx, asked, &offer, None)? {
        return Ok(ConnectionReport {
            meanwhile: Some(until_ours_answers()),
            agreement: Some(offer),
            ..standing(begun)
        });
    }
    Box::pin(resumed(ctx)).await?;
    Ok(ConnectionReport {
        unwired: wired_again(ctx).await,
        ..none()
    })
}

/// What a leave that takes the accounts of `going` out and did not end has still to take out of
/// the server of `connected`.
pub(super) fn unfinished(connected: &Connected, going: &[String]) -> ConnectionLeaving {
    ConnectionLeaving {
        account: connected.account.as_ref().map(|one| one.name.clone()),
        keys: connected.keys.iter().map(|key| key.app.clone()).collect(),
        people: connected
            .people
            .iter()
            .map(|one| ConnectionPerson {
                name: one.name.clone(),
                stays: !going.contains(&one.id),
            })
            .collect(),
        forgets: false,
        left: unsure(connected),
    }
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
            meanwhile: Some(until_ours_answers()),
            agreement: Some(offer),
            leaving: Some(leaving),
            ..standing(connected)
        });
    }
    left_as_seen(ctx, candidate, connected).await?;
    if let Some(now) = recorded(ctx)? {
        return Err(Box::new(refusing::already(&now.server.name)));
    }
    Ok(ConnectionReport {
        leaving: Some(leaving),
        unwired: wired_again(ctx).await,
        ..none()
    })
}

/// Finish what a run before this one began and was cut off in: leaving the server, or letting
/// the stack reach it.
///
/// # Errors
///
/// Why it could not be finished, which leaves it begun: nothing is to be made there anew.
pub(crate) async fn resumed(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let Some(connected) = recorded(ctx)?.filter(|_| !ctx.dry_run) else {
        return Ok(());
    };
    if !connected.returning && connected.leaving.is_none() {
        if connected.account.is_some() && connected.reach != Reach::Open {
            return Box::pin(reachable(ctx, &Candidate::here(ctx)?)).await;
        }
        return Ok(());
    }
    let candidate = Candidate::here(ctx)?;
    if connected.returning {
        return Box::pin(left(ctx, &candidate)).await;
    }
    if let Some(adapter) = there(ctx, &candidate, &connected).await {
        let there_still = Box::pin(taken_out(ctx, &candidate, &adapter))
            .await?
            .there_still;
        if there_still.is_empty() {
            return Box::pin(ended(ctx, &candidate)).await;
        }
        let name = &connected.server.name;
        return Err(Box::new(refusing::there_still(name, &there_still)));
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

/// The report of a server left with `there_still`, the connection forgotten where nothing is
/// or it is to be forgotten with it.
async fn finished(
    ctx: &Ctx,
    candidate: &Candidate,
    (leaving, out): (ConnectionLeaving, Out),
    forget: bool,
) -> Result<ConnectionReport, Box<Problem>> {
    let forgotten = out.there_still.is_empty() || forget;
    let left = out
        .there_still
        .into_iter()
        .chain(out.taken_for_gone)
        .chain(leaving.left)
        .collect();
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
        leaving,
        ..read(ctx)?
    })
}

/// Wire the stack to the server lemonfiber runs, and answer how many connections are left to be
/// made. What kept it from being wired at all is said, and counts as one.
pub(super) async fn wired_again(ctx: &Ctx) -> usize {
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

#[cfg(test)]
mod tests;
