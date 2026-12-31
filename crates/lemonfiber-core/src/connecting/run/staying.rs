//! What lemonfiber made at a server it does not run, by name, for whoever has to look for it
//! there once lemonfiber keeps no list of it.

use std::collections::BTreeSet;

use crate::app::targets::connected::{recorded, Account, Connected};
use crate::app::Ctx;
use crate::model::ConnectionLeft;
use crate::uninstall::Outside;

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

/// Each thing lemonfiber began to make there and never learned the outcome of.
pub(super) fn unsure(connected: &Connected) -> Vec<ConnectionLeft> {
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

/// The name of everything lemonfiber made there but people's accounts.
pub(super) fn made_there(connected: &Connected, account: &Account) -> Vec<String> {
    std::iter::once(account.name.clone())
        .chain(connected.keys.iter().map(|key| key.app.clone()))
        .collect()
}

/// Why something may be there that lemonfiber cannot take out.
const UNSURE: &str = "lemonfiber began to make it and never learned whether it was made. Look \
                      for it there, and remove it only if you did not make it yourself";
