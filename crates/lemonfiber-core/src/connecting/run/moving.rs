//! Another address for the server that is connected: proved as the first one was, taken only
//! where that same server answers, and put back where the stack cannot reach it there.

use super::{given, proved, reached, standing, started, Candidate};
use crate::app::targets::connected::{recorded, Connected, Server};
use crate::app::{record, Connecting, Ctx};
use crate::config::paths::CONNECTED;
use crate::connecting::refusing;
use crate::error::Problem;
use crate::line::Line;
use crate::model::{ConnectionReport, ConnectionStanding};

/// Prove the connected server at the address in `asked`, and reach it there from now on
/// where the operator agreed.
pub(super) async fn moved(ctx: &Ctx, asked: &Connecting) -> Result<ConnectionReport, Box<Problem>> {
    let Some(connected) = recorded(ctx)? else {
        return Err(Box::new(refusing::none_connected()));
    };
    let candidate = Candidate::here(ctx)?;
    let household = asked.household.clone();
    let given = given(&Connecting {
        household: household.or_else(|| connected.household.clone()),
        ..asked.clone()
    })?;
    let proved = proved(ctx, &candidate.own, &given).await?;
    if proved.stated.id != connected.server.id {
        return Err(Box::new(refusing::not_the_connected(
            &connected.server.name,
            given.address.as_str(),
        )));
    }
    let next = Connected {
        address: given.address.as_str().to_owned(),
        household: given
            .household
            .as_ref()
            .filter(|one| **one != given.address)
            .map(|address| address.as_str().to_owned()),
        server: Server {
            id: proved.stated.id,
            name: proved.stated.name,
            version: proved.stated.version,
        },
        line: Line {
            address: given.address.as_str().to_owned(),
            certificate_sha256: given.certificate,
            this_machine: proved.this_machine.into_iter().collect(),
            ..connected.line.clone()
        },
        ..connected.clone()
    };
    let offer = offer(&connected, &next);
    let answered = asked.agreement.as_deref();
    if answered.is_some_and(|name| name != offer) {
        return Err(Box::new(refusing::offer_moved(&offer)));
    }
    if ctx.dry_run || answered.is_none() {
        return Ok(ConnectionReport {
            standing: ConnectionStanding::Moving,
            agreement: Some(offer),
            ..standing(&next)
        });
    }
    placed(ctx, &next)?;
    if let Err(why) = reached(ctx, &candidate, &next).await {
        placed(ctx, &connected)?;
        let _ = started(ctx, &candidate).await;
        return Err(why);
    }
    Ok(standing(&next))
}

/// Where the server is written down as `connected` says, and nothing else of the record
/// changed.
fn placed(ctx: &Ctx, connected: &Connected) -> Result<(), Box<Problem>> {
    record::changed::<Option<Connected>>(ctx, CONNECTED, &mut |kept| {
        if let Some(kept) = kept {
            kept.address.clone_from(&connected.address);
            kept.household.clone_from(&connected.household);
            kept.server = connected.server.clone();
            kept.line = connected.line.clone();
        }
    })
}

/// The name of the offer to move from where `connected` says to where `next` does.
fn offer(connected: &Connected, next: &Connected) -> String {
    let said = |one: &Connected| {
        [
            one.address.clone(),
            one.household.clone().unwrap_or_default(),
            one.line.certificate_sha256.clone().unwrap_or_default(),
        ]
    };
    let words = [said(connected), said(next)].concat();
    let words: Vec<&str> = std::iter::once(next.server.id.as_str())
        .chain(words.iter().map(String::as_str))
        .collect();
    crate::agreement::sealed(&words)
}

#[cfg(test)]
mod tests;
