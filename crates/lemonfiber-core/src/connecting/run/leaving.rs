//! Leaving the server that is connected: what lemonfiber made there is listed first, and taken
//! out once the operator agreed, the people they named before the keys and lemonfiber's own
//! account last, since everything before it is done as that account.
//!
//! That it is being left is written down before anything is taken out, so a run cut off is
//! finished by the next. A server that does not answer is left as it is, unless the operator
//! says to forget it, which leaves everything there and names it.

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
use crate::ports::service::Failure;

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
        if !ctx.dry_run {
            left(ctx, &candidate).await?;
        }
        return Ok(none());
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
        account: account.name.clone(),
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
        left: Vec::new(),
    };
    let offer = offer(&connected, &leaving);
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
    finished(ctx, &candidate, (leaving, there_still)).await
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

/// The name of the offer to leave `connected` as `leaving` says.
fn offer(connected: &Connected, leaving: &ConnectionLeaving) -> String {
    let mut words = vec![
        connected.server.id.as_str(),
        leaving.account.as_str(),
        if leaving.forgets { "forget" } else { "leave" },
    ];
    words.extend(leaving.keys.iter().map(String::as_str));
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
    let mut there_still = Vec::new();
    if let Some(household) = candidate.server.identifying(ctx).await {
        for one in connected
            .people
            .iter()
            .filter(|one| going.contains(&one.id))
        {
            if let Err(failure) = household.withdraw(&one.id).await {
                there_still.push(still(&one.name, &failure));
            }
        }
    }
    if let Some(server) = candidate.server.administering(ctx).await {
        let ending = format!("-{}", connected.mark);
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
    }
    if let Some(account) = connected.account.filter(|_| there_still.is_empty()) {
        if let Err(failure) = adapter.leave(&account.id).await {
            there_still.push(still(&account.name, &failure));
        }
    }
    Ok(there_still)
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
        .chain(connected.minting.iter().cloned())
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

/// Why what lemonfiber made at a server that is forgotten is there still.
const NOT_ANSWERING: &str = "the server did not answer, so nothing was taken out of it";

/// The report of a server left with `there_still`, the connection forgotten where nothing is
/// or the server is left with it.
async fn finished(
    ctx: &Ctx,
    candidate: &Candidate,
    (leaving, there_still): (ConnectionLeaving, Vec<ConnectionLeft>),
) -> Result<ConnectionReport, Box<Problem>> {
    let forgotten = there_still.is_empty() || leaving.forgets;
    let leaving = Some(ConnectionLeaving {
        left: there_still,
        ..leaving
    });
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

/// Forget the connection and the password of the account lemonfiber had there, and start the
/// server lemonfiber runs in its place.
async fn ended(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    let _ = forget_secret(
        ctx,
        crate::config::CONNECTED_SERVER_PASSWORD_KEY,
        super::DOING,
    );
    left(ctx, candidate).await
}

#[cfg(test)]
mod tests;
