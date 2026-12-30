//! The media server lemonfiber is connected to and does not run.
//!
//! Whether lemonfiber runs the media server is answered here and nowhere else, from the
//! record of the connection beside the environment file. Every call to an adapter that
//! answers for such a server is held to the acts listed here, before it leaves: one on no
//! list is not sent. A record that is there and cannot be read says no server is
//! lemonfiber's own, so every media server is held to the lists until it reads again.

use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::server::connect;
use lemonfiber_contract::client::{Call, Permit};
use serde::{Deserialize, Serialize};

use crate::app::Command;
use crate::app::{record, Ctx};
use crate::config::paths;
use crate::error::codes::seed::SERVICE_LEFT_TO_OPERATOR;
use crate::error::{Problem, Remedy};
use crate::instant::Instant;
use crate::wiring::{Fillers, Operated};

mod keys;
mod people;

/// An act of a contract: the capability, and the operation.
type Act = (&'static str, &'static str);

/// The acts that read, and leave the server as it was.
const READING: [Act; 31] = [
    (source::CAPABILITY, "startup_completed"),
    (source::CAPABILITY, "household"),
    (source::CAPABILITY, "standing"),
    (source::CAPABILITY, "when_invited"),
    (source::CAPABILITY, "libraries"),
    (source::CAPABILITY, "ratings"),
    (source::CAPABILITY, "country"),
    (source::CAPABILITY, "sessions"),
    (source::CAPABILITY, "signs_devices_in"),
    (source::CAPABILITY, "passwords_changed"),
    (serve::CAPABILITY, "title"),
    (serve::CAPABILITY, "part_way"),
    (serve::CAPABILITY, "picture"),
    (serve::CAPABILITY, "holdings"),
    (serve::CAPABILITY, "playing"),
    (serve::CAPABILITY, "has_item"),
    (serve::CAPABILITY, "series_held"),
    (serve::CAPABILITY, "answers_to"),
    (serve::CAPABILITY, "listed_as"),
    (serve::CAPABILITY, "known_proxies"),
    (serve::CAPABILITY, "allowed_origins"),
    (serve::CAPABILITY, "declared"),
    (serve::CAPABILITY, "sessions"),
    (serve::CAPABILITY, "played"),
    (serve::CAPABILITY, "channels"),
    (serve::CAPABILITY, "guide"),
    (claim::CAPABILITY, "owner"),
    (claim::CAPABILITY, "claimed_by"),
    (connect::CAPABILITY, "who"),
    (connect::CAPABILITY, "guessing"),
    (connect::CAPABILITY, "sees"),
];

/// The acts on lemonfiber's own account there: made, given another password and taken away.
const COMING_AND_GOING: [Act; 4] = [
    (connect::CAPABILITY, "ask_in"),
    (connect::CAPABILITY, "let_in"),
    (connect::CAPABILITY, "leave"),
    (source::CAPABILITY, "replace_admin_password"),
];

/// The acts a person signed in does on their own account: signing a device in and out,
/// and watching.
const THEIR_OWN: [Act; 9] = [
    (source::CAPABILITY, "whoever"),
    (source::CAPABILITY, "sign_in_by_code"),
    (source::CAPABILITY, "signed_by_code"),
    (serve::CAPABILITY, "signed_in"),
    (serve::CAPABILITY, "sign_out"),
    (serve::CAPABILITY, "approve_code"),
    (serve::CAPABILITY, "progressed"),
    (serve::CAPABILITY, "tune"),
    (serve::CAPABILITY, "untune"),
];

/// The acts on a key: each is held to the keys lemonfiber made there.
const ON_KEYS: [Act; 6] = [
    (serve::CAPABILITY, "filed_as"),
    (serve::CAPABILITY, "dated"),
    (serve::CAPABILITY, "astray"),
    (serve::CAPABILITY, "account"),
    (serve::CAPABILITY, "mint"),
    (serve::CAPABILITY, "revoke"),
];

/// The acts on a person's account: each is held to the accounts lemonfiber made there.
const ON_PEOPLE: [Act; 10] = [
    (source::CAPABILITY, "invite"),
    (source::CAPABILITY, "claim"),
    (source::CAPABILITY, "unclaim"),
    (source::CAPABILITY, "allow"),
    (source::CAPABILITY, "claimable"),
    (source::CAPABILITY, "suspend"),
    (source::CAPABILITY, "reset"),
    (source::CAPABILITY, "unhold"),
    (source::CAPABILITY, "opens_without_password"),
    (source::CAPABILITY, "withdraw"),
];

/// Said of an act left to whoever runs the server.
const NOT_RUN: &str = "lemonfiber does not run this media server, so it changed nothing there";

/// Said where the record of the connection cannot be read.
const UNREAD: &str = "the record of which media server lemonfiber is connected to could not be \
                      read, so nothing was changed on it";

/// The record of the connection to a media server lemonfiber does not run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Connected {
    /// The id of the stack's service whose place the server takes.
    pub(crate) service: String,
    /// What the name of everything lemonfiber makes there ends in, this stack's alone.
    pub(crate) mark: String,
    /// The server, as it was proved.
    pub(crate) server: Server,
    /// The address the operator gave it.
    pub(crate) address: String,
    /// The address the household opens it at, where the operator gave another.
    #[serde(default)]
    pub(crate) household: Option<String>,
    /// The account lemonfiber made for itself there; nothing until it is let in.
    #[serde(default)]
    pub(crate) account: Option<Account>,
    /// The line that stands in its place in the stack.
    pub(crate) line: crate::line::Line,
    /// Each key lemonfiber made there and has not revoked.
    #[serde(default)]
    pub(crate) keys: Vec<keys::Made>,
    /// The name of each key lemonfiber began to make there and never read back.
    #[serde(default)]
    pub(crate) minting: Vec<String>,
    /// Each person lemonfiber made an account for there and has not removed.
    #[serde(default)]
    pub(crate) people: Vec<Account>,
    /// The name of each person lemonfiber began to make an account for and never read back.
    #[serde(default)]
    pub(crate) inviting: Vec<String>,
    /// The ids of the people whose accounts go, from when the operator agreed to leave the
    /// server until everything lemonfiber made there is out of it.
    #[serde(default)]
    pub(crate) leaving: Option<Vec<String>>,
    /// The code its owner can approve there, until lemonfiber is let in.
    #[serde(default)]
    pub(crate) code: Option<Code>,
    /// The request service that starts over once lemonfiber is let in, until it has.
    #[serde(default)]
    pub(crate) starting_over: Option<StartingOver>,
}

/// A request service that knows the people of another media server, whose backup was found
/// readable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StartingOver {
    /// The id of the service.
    pub(crate) service: String,
    /// What it is called.
    pub(crate) name: String,
    /// The plugin that brings it.
    pub(crate) plugin: String,
    /// Whether it stands as at its first start.
    #[serde(default)]
    pub(crate) emptied: bool,
}

/// The server lemonfiber is connected to, as it was proved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Server {
    /// The id it tells itself apart by.
    pub(crate) id: String,
    /// The name its owner gave it.
    pub(crate) name: String,
    /// The release it ran.
    pub(crate) version: String,
}

/// A code the server's owner can approve there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Code {
    /// The code, as it is typed there.
    pub(crate) code: String,
    /// When it can be approved no more.
    pub(crate) ends: Instant,
}

/// An account lemonfiber made there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Account {
    /// Its name.
    pub(crate) name: String,
    /// Its id there.
    pub(crate) id: String,
}

/// What holds calls to the adapter answering for `service` to the acts allowed on a server
/// lemonfiber does not run: nothing where lemonfiber runs it. `media` is whether that
/// adapter answers for a media server at all.
pub(crate) fn permit(ctx: &Ctx, service: &str, media: bool) -> Option<Arc<dyn Permit>> {
    let ledger = match recorded(ctx) {
        Ok(connected) => {
            let connected = connected.filter(|connected| connected.service == service)?;
            Some(Ledger {
                ctx: ctx.clone(),
                mark: connected.mark,
            })
        }
        Err(_) if media => None,
        Err(_) => return None,
    };
    Some(Arc::new(Held { ledger }))
}

/// `fillers`, the service whose place the connected server takes standing for that server.
pub(crate) fn standing_in(ctx: &Ctx, fillers: Fillers) -> Fillers {
    match recorded(ctx) {
        Ok(Some(connected)) => fillers.with_operated(
            &connected.service,
            &Operated {
                server: connected.server.id,
                account: connected.account.map(|account| account.name),
            },
        ),
        Ok(None) | Err(_) => fillers,
    }
}

/// Whether the service `id` stands for a server the operator runs themselves.
pub(crate) fn stands_for_theirs(ctx: &Ctx, id: &str) -> bool {
    matches!(recorded(ctx), Ok(Some(connected)) if connected.service == id)
}

/// Whether `command` may be carried out where the operator runs the media server: not where
/// it names that server to be started, stopped, restarted or updated.
///
/// # Errors
///
/// The refusal, which leaves it to whoever runs the server.
pub(crate) fn permitted(command: &Command, ctx: &Ctx) -> Result<(), Box<Problem>> {
    if command
        .acted_on()
        .iter()
        .any(|id| stands_for_theirs(ctx, id))
    {
        return Err(Box::new(Problem::new(
            SERVICE_LEFT_TO_OPERATOR,
            "that is your own media server, which lemonfiber never starts, stops or updates",
            "Nothing was changed.",
            Remedy::new("Do that where the server itself runs"),
        )));
    }
    Ok(())
}

/// Say of the service among `services` whose place the connected server takes that it stands
/// for that server, where it is and whether it answers.
pub(crate) async fn shown(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    services: &mut [crate::docker::Service],
) {
    let Ok(Some(connected)) = recorded(ctx) else {
        return;
    };
    let Some(service) = services
        .iter_mut()
        .find(|service| service.id == connected.service)
    else {
        return;
    };
    let answers = match super::hosted(ctx, manifest) {
        Some(server) => server.ready(ctx).await,
        None => false,
    };
    let folders = if answers {
        crate::connecting::run::folders(ctx, &connected).await
    } else {
        Vec::new()
    };
    service.own = Some(crate::docker::OwnServer {
        name: connected.server.name,
        address: connected.household.unwrap_or(connected.address),
        answers,
        folders,
    });
}

/// The record of the connection, where there is one.
///
/// # Errors
///
/// Where it is there and cannot be read, naming it.
pub(crate) fn recorded(ctx: &Ctx) -> Result<Option<Connected>, Box<Problem>> {
    let at = super::beside_env(ctx, paths::CONNECTED);
    record::read(at.as_deref())
}

/// Holds each call to the lists.
struct Held {
    /// What lemonfiber made there; nothing where the record of it cannot be read.
    ledger: Option<Ledger>,
}

/// Said where the connection ended while something there was being asked about.
const ENDED: &str = "lemonfiber is no longer connected to this media server";

/// Said where what crossed is not what the act posts or answers.
const MISREAD: &str = "what was asked could not be read, so nothing was done with it";

/// What lemonfiber made on the server it is connected to, as the record holds it.
struct Ledger {
    ctx: Ctx,
    /// What the name of each key made there ends in.
    mark: String,
}

impl Ledger {
    /// The record as it stands.
    fn made(&self) -> Result<Connected, String> {
        recorded(&self.ctx)
            .map_err(|_| UNREAD.to_owned())?
            .ok_or_else(|| ENDED.to_owned())
    }

    /// Change the record as `change` does.
    fn change(&self, change: &dyn Fn(&mut Connected)) -> Result<(), String> {
        self.made()?;
        record::changed::<Option<Connected>>(&self.ctx, paths::CONNECTED, &mut |kept| {
            if let Some(connected) = kept {
                change(connected);
            }
        })
        .map_err(|problem| problem.summary)
    }
}

/// `text` read as what an act posts or answers.
fn posted<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|_| MISREAD.to_owned())
}

impl Permit for Held {
    fn asking(&self, call: Call<'_>) -> Result<Option<String>, String> {
        let act = (call.capability, call.operation);
        let listed =
            READING.contains(&act) || THEIR_OWN.contains(&act) || COMING_AND_GOING.contains(&act);
        let tried_open = act == (source::CAPABILITY, "whoever") && !names_a_password(call.asked);
        if listed && !tried_open {
            return Ok(None);
        }
        let ledger = self.ledger.as_ref().ok_or(UNREAD)?;
        if ON_KEYS.contains(&act) {
            return ledger.asking_of_a_key(call);
        }
        if ON_PEOPLE.contains(&act) {
            return ledger.asking_of_a_person(call).map(|()| None);
        }
        Err(NOT_RUN.to_owned())
    }

    fn answering(&self, call: Call<'_>, answer: &str) -> Result<Option<String>, String> {
        let act = (call.capability, call.operation);
        match &self.ledger {
            Some(ledger) if ON_KEYS.contains(&act) => ledger.answering_of_a_key(call, answer),
            Some(ledger) if ON_PEOPLE.contains(&act) => {
                ledger.answering_of_a_person(call, answer).map(|()| None)
            }
            _ => Ok(None),
        }
    }
}

/// Whether a sign-in posting `asked` carries a password, an account being never tried
/// without one.
fn names_a_password(asked: &str) -> bool {
    serde_json::from_str::<source::whoever::Asked>(asked)
        .is_ok_and(|asked| !asked.password.is_empty())
}

#[cfg(test)]
mod tests;
