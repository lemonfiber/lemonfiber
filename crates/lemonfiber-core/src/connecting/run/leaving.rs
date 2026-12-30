//! Leaving the server that is connected: what lemonfiber made there is listed first, and taken
//! out once the operator agreed, the people they named before the keys and lemonfiber's own
//! account last, since everything before it is done as that account. What could not be taken
//! out is named, and so is what lemonfiber began to make and never learned the outcome of.
//!
//! That it is being left is written down before anything is taken out, so a run cut off is
//! finished by the next. A server that does not answer is left as it is, unless the operator
//! says to forget the connection, which ends it whatever is there still.

use lemonfiber_contract::capabilities::server::connect;

use super::{left, none, read, standing, Candidate};
use crate::app::targets::connected::{recorded, Account, Connected};
use crate::app::targets::forget_secret;
use crate::app::{record, Ctx, Leaving};
use crate::config::paths::CONNECTED;
use crate::connecting::refusing;
use crate::error::Problem;
use crate::model::{
    ConnectionLeaving, ConnectionLeft, ConnectionPerson, ConnectionReport, ConnectionStanding,
};
use crate::ports::service::{Connecting as _, Failure};

/// Leave the connected server as `asked`.
pub(super) async fn disconnected(
    ctx: &Ctx,
    asked: &Leaving,
) -> Result<ConnectionReport, Box<Problem>> {
    let Some(connected) = recorded(ctx)? else {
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
    let offer = offer(&connected, &leaving, asked.forget);
    let answered = asked.agreement.as_deref();
    if answered.is_some_and(|name| name != offer) {
        return Err(Box::new(refusing::offer_moved(&offer)));
    }
    if ctx.dry_run || answered.is_none() {
        return Ok(ConnectionReport {
            standing: ConnectionStanding::Leaving,
            makes: Vec::new(),
            agreement: Some(offer),
            leaving: Some(leaving),
            ..standing(&connected)
        });
    }
    let there_still = match adapter {
        None => all_of_it(&connected, &account),
        Some(adapter) => {
            begun(ctx, &going)?;
            taken_out(ctx, &candidate, &adapter).await?
        }
    };
    finished(ctx, &candidate, (leaving, there_still), asked.forget).await
}

/// Leave a server that never let lemonfiber in, where nothing was made, once the operator
/// agreed that the stack goes back to the one lemonfiber runs.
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
        left: Vec::new(),
    };
    let offer = offer(connected, &leaving, false);
    let answered = asked.agreement.as_deref();
    if answered.is_some_and(|name| name != offer) {
        return Err(Box::new(refusing::offer_moved(&offer)));
    }
    if ctx.dry_run || answered.is_none() {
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
    let begun = recorded(ctx)?.is_some_and(|connected| connected.leaving.is_some());
    if !begun || ctx.dry_run {
        return Ok(());
    }
    let candidate = Candidate::here(ctx)?;
    let Some(connected) = recorded(ctx)? else {
        return Ok(());
    };
    if let Some(adapter) = there(ctx, &candidate, &connected).await {
        if taken_out(ctx, &candidate, &adapter).await?.is_empty() {
            return ended(ctx, &candidate).await;
        }
    }
    let there_still: Vec<String> = connected.keys.iter().map(|key| key.app.clone()).collect();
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
/// connection ends with something there still.
fn offer(connected: &Connected, leaving: &ConnectionLeaving, forget: bool) -> String {
    let mut words = vec![
        connected.server.id.as_str(),
        leaving.account.as_deref().unwrap_or_default(),
        if leaving.forgets { "silent" } else { "answers" },
        if forget { "forget" } else { "keep" },
    ];
    words.extend(leaving.keys.iter().map(String::as_str));
    words.extend(leaving.left.iter().map(|one| one.what.as_str()));
    for person in &leaving.people {
        words.push(&person.name);
        words.push(if person.stays { "stays" } else { "goes" });
    }
    crate::agreement::sealed(&words)
}

/// Write down that the server is being left, the accounts of `going` with it.
fn begun(ctx: &Ctx, going: &[String]) -> Result<(), Box<Problem>> {
    record::changed::<Option<Connected>>(ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            connected.leaving = Some(going.to_vec());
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
        if let Err(failure) = adapter.leave(&account.id).await {
            there_still.push(still(&account.name, &failure));
        }
    }
    Ok(there_still)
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
const UNSURE: &str = "lemonfiber began to make it and never learned whether it was made, so look \
                      for it there and remove it yourself";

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
        return Ok(ConnectionReport { leaving, ..none() });
    }
    Ok(ConnectionReport {
        standing: ConnectionStanding::Leaving,
        makes: Vec::new(),
        leaving,
        ..read(ctx)?
    })
}

/// Forget the connection, the password of the account lemonfiber had there and the path the
/// server knew the media folder under, and start the server lemonfiber runs in its place.
async fn ended(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    if let Some(connected) = recorded(ctx)? {
        super::starting_over::left(ctx, &connected).await?;
    }
    let _ = forget_secret(
        ctx,
        crate::config::CONNECTED_SERVER_PASSWORD_KEY,
        super::DOING,
    );
    crate::settings::noted(ctx, crate::settings::own::MEDIA_FOLDER_THERE, None)?;
    left(ctx, candidate).await
}

#[cfg(test)]
mod tests;
