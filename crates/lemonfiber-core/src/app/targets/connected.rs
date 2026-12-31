//! The media server lemonfiber is connected to and does not run.
//!
//! Whether lemonfiber runs the media server is answered here and nowhere else, from the
//! record of the connection beside the environment file. Every call to an adapter that
//! answers for such a server is held to the acts listed here, before it leaves: one on no
//! list is not sent. A record that is there and cannot be read says no server is
//! lemonfiber's own, so every media server is held to the lists until it reads again.

use serde::{Deserialize, Serialize};

use crate::app::Command;
use crate::app::{record, Ctx};
use crate::config::held::Hold;
use crate::config::paths;
use crate::error::codes::seed::SERVICE_LEFT_TO_OPERATOR;
use crate::error::{Problem, Remedy};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::plugin::Installed;
use crate::ports::service::LocksOf;
use crate::wiring::{Chosen, Fillers, Operated, Substitution, FILLS_KEY};
use lemonfiber_contract::capabilities::{identity::source, media::serve};

mod holding;
mod keys;
mod people;

pub(crate) use holding::permit;
use holding::{posted, Ledger, MISREAD};
pub(crate) use keys::filed_for;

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
    /// Each name lemonfiber asked for an account of its own under and never read back.
    #[serde(default)]
    pub(crate) letting_in: Vec<String>,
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
    /// Whether lemonfiber's own account there was asked to be removed.
    #[serde(default)]
    pub(crate) own_going: bool,
    /// Whether the server lemonfiber runs takes its place again: the line stands no more, and
    /// nothing is handed to the adapter until that server answers.
    #[serde(default)]
    pub(crate) returning: bool,
    /// Who in the stack can reach whichever server stands in its place.
    #[serde(default)]
    pub(crate) reach: Reach,
    /// The code its owner can approve there, until lemonfiber is let in.
    #[serde(default)]
    pub(crate) code: Option<Code>,
    /// The request service that starts over once lemonfiber is let in, until it has.
    #[serde(default)]
    pub(crate) starting_over: Option<StartingOver>,
}

/// Who in the stack can reach the server that stands in the media server's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Reach {
    /// The filler that answers for it and nothing else, so no credential and nobody's password
    /// meant for the one that stood there before is sent to it.
    #[default]
    Apart,
    /// Everything that asks for it, once it is started again.
    Opening,
    /// Everything that asks for it.
    Open,
}

/// Whether nobody can watch or sign in through the stack, since another media server takes the
/// place of the one before it and that is not finished.
pub(crate) fn shut(ctx: &Ctx) -> bool {
    recorded(ctx)
        .ok()
        .flatten()
        .is_some_and(|connected| connected.closed() || connected.reach != Reach::Open)
}

impl Connected {
    /// Whether nobody signs in through its filler: before its owner let lemonfiber in, and while
    /// the server lemonfiber runs takes its place again.
    pub(crate) fn closed(&self) -> bool {
        self.account.is_none() || self.returning
    }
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
    /// Where the backup of everything it held until it was emptied is.
    #[serde(default)]
    pub(crate) kept: Option<String>,
    /// Whether it starts over as the stack goes back to the server lemonfiber runs.
    #[serde(default)]
    pub(crate) going_back: bool,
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

/// `fillers`, the service whose place the connected server takes standing for that server.
pub(crate) fn standing_in(ctx: &Ctx, fillers: Fillers) -> Fillers {
    match recorded(ctx) {
        Ok(Some(connected)) => fillers.with_operated(
            &connected.service,
            &Operated {
                server: connected.server.id,
                account: connected
                    .account
                    .filter(|_| !connected.returning)
                    .map(|account| account.name),
            },
        ),
        Ok(None) | Err(_) => fillers,
    }
}

/// Whether the service `id` stands for a server the operator runs themselves.
pub(crate) fn stands_for_theirs(ctx: &Ctx, id: &str) -> bool {
    matches!(recorded(ctx), Ok(Some(connected)) if connected.service == id && !connected.returning)
}

/// Whether the account `id` was on the connected server before lemonfiber.
pub(crate) fn there_before(ctx: &Ctx, id: &str) -> bool {
    matches!(recorded(ctx), Ok(Some(connected)) if connected.people.iter().all(|one| one.id != id))
}

/// Whose locks for wrong passwords may be taken over at the media server `service`: everybody's
/// where lemonfiber runs it, and at a connected one those of the accounts lemonfiber made there.
/// Nobody's where the record cannot be read.
pub(crate) fn whose_locks(ctx: &Ctx, service: &str) -> LocksOf {
    let accounts = match recorded(ctx) {
        Ok(Some(connected)) if connected.service == service => {
            connected.people.into_iter().map(|one| one.id).collect()
        }
        Ok(_) => return LocksOf::Everybody,
        Err(_) => Vec::new(),
    };
    LocksOf::Named { accounts }
}

/// Whether a session on the account `id` may be opened, or something written on it as the
/// person it is of: where lemonfiber runs the server or made the account, and otherwise only
/// for that person, signed in to it.
///
/// # Errors
///
/// Why not, in words.
pub(crate) fn opened_as(ctx: &Ctx, id: &str) -> Result<(), &'static str> {
    let ours = recorded(ctx)
        .map_err(|_| UNREAD)?
        .is_none_or(|connected| connected.people.iter().any(|one| one.id == id));
    if ours || ctx.speaking.as_deref() == Some(id) {
        Ok(())
    } else {
        Err(people::ONLY_THEM)
    }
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

/// What a media server fills that a connected one has to go on filling.
const FILLED: [&str; 2] = [serve::CAPABILITY, source::CAPABILITY];

/// Refuse to take any of `going` out of its place while it stands for a server the operator
/// runs themselves, which is disconnected first.
///
/// # Errors
///
/// The refusal, or that the record of the connection cannot be read.
pub(crate) fn kept_in_place(ctx: &Ctx, going: &[&str]) -> Result<(), Box<Problem>> {
    let Some(connected) = recorded(ctx)?.filter(|one| going.contains(&one.service.as_str())) else {
        return Ok(());
    };
    Err(Box::new(if connected.returning {
        crate::connecting::refusing::not_back(&called(ctx, &connected.service))
    } else {
        crate::connecting::refusing::still_connected(&connected.server.name)
    }))
}

/// What the service `id` of the stack is called, or its id where nothing says.
fn called(ctx: &Ctx, id: &str) -> String {
    here(ctx)
        .and_then(|fillers| fillers.service(id).map(|one| one.name.clone()))
        .unwrap_or_else(|| id.to_owned())
}

/// Every service of the stack here, where its manifest can be read.
fn here(ctx: &Ctx) -> Option<Fillers> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    Some(super::fillers_here(ctx, &manifest))
}

/// [`kept_in_place`], of each of `fillers` and of the server each stands in front of.
fn kept_behind(ctx: &Ctx, fillers: &[&str]) -> Result<(), Box<Problem>> {
    if fillers.is_empty() {
        return Ok(());
    }
    let standing = here(ctx);
    let servers = fillers.iter().filter_map(|id| {
        let standing = standing.as_ref()?;
        let server = standing.fronted_by(standing.service(id)?)?;
        Some(server.id.as_str())
    });
    let going: Vec<&str> = fillers.iter().copied().chain(servers).collect();
    kept_in_place(ctx, &going)
}

/// [`kept_in_place`], of each service of `was` that `would`, the version taking its place, can no
/// longer have stand for a server the operator runs: gone, not made for it, or of a plugin that
/// no longer fills what a media server fills.
///
/// # Errors
///
/// As [`kept_in_place`].
pub(crate) fn kept_by(ctx: &Ctx, was: &Installed, would: &Installed) -> Result<(), Box<Problem>> {
    let fills = |installed: &Installed, capability: &str| {
        let mut services = installed.services.iter();
        services.any(|one| one.provides.iter().any(|provided| provided == capability))
    };
    let on = FILLED
        .iter()
        .all(|capability| fills(would, capability) || !fills(was, capability));
    let stands = |service: &str| {
        let mut services = would.services.iter();
        on && services.any(|one| one.service == service && one.fields.own.is_some())
    };
    let going: Vec<&str> = was
        .services
        .iter()
        .map(|one| one.service.as_str())
        .filter(|service| !stands(service))
        .collect();
    kept_in_place(ctx, &going)
}

/// Refuse to stop or take over what else runs on this machine while a server the operator runs
/// on it is connected.
///
/// # Errors
///
/// The refusal, or that the record of the connection cannot be read.
pub(crate) fn kept_running(ctx: &Ctx) -> Result<(), Box<Problem>> {
    match recorded(ctx)? {
        Some(connected) if !connected.line.this_machine.is_empty() => Err(Box::new(
            crate::connecting::refusing::runs_here(&connected.server.name),
        )),
        Some(_) | None => Ok(()),
    }
}

/// [`kept_in_place`], of what `substitution` stops or has another service fill. Where nothing is
/// chosen to fill it yet, that is the server that is connected.
///
/// # Errors
///
/// As [`kept_in_place`].
pub(crate) fn kept_filling(ctx: &Ctx, substitution: &Substitution) -> Result<(), Box<Problem>> {
    let was = substitution
        .was
        .iter()
        .filter(|_| FILLED.contains(&substitution.capability.as_str()));
    let along = substitution.along.iter().filter_map(|one| one.was.as_ref());
    let undecided = substitution.was.is_none()
        && FILLED.contains(&substitution.capability.as_str())
        && kept_behind(ctx, &[&substitution.now]).is_ok();
    let connected = recorded(ctx)?.filter(|_| undecided);
    let connected = connected.map(|connected| connected.service);
    let going: Vec<&str> = substitution
        .stops
        .iter()
        .chain(was)
        .chain(along)
        .chain(connected.as_ref())
        .map(String::as_str)
        .collect();
    kept_behind(ctx, &going)
}

/// [`kept_in_place`], of each service `run` chose that putting it back would choose no more.
///
/// # Errors
///
/// As [`kept_in_place`], where `run` made such a choice.
pub(crate) fn kept_chosen(ctx: &Ctx, run: &[&Change]) -> Result<(), Box<Problem>> {
    let mut going: Vec<String> = Vec::new();
    for change in run {
        if let Kind::Set {
            key,
            previous,
            current,
        } = &change.kind
        {
            if key == FILLS_KEY {
                let before = Chosen::read(previous.as_deref());
                let after = Chosen::read(Some(current));
                going.extend(
                    FILLED
                        .iter()
                        .filter(|one| before.filler(one) != after.filler(one))
                        .filter_map(|one| after.filler(one))
                        .map(str::to_owned),
                );
            }
        }
    }
    let going: Vec<&str> = going.iter().map(String::as_str).collect();
    kept_behind(ctx, &going)
}

/// Say of the service among `services` whose place the connected server takes that it stands
/// for that server, where it is and whether it answers.
pub(crate) async fn shown(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    services: &mut [crate::docker::Service],
) {
    let Some(connected) = (recorded(ctx).ok().flatten()).filter(|one| !one.returning) else {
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

/// Hold the record still until what is answered is dropped: what is written where the adapter
/// reads its credential is written under it alone, so the two never say different servers.
///
/// # Errors
///
/// Why it could not be held, in words.
pub(crate) fn still(ctx: &Ctx) -> Result<Option<Hold>, String> {
    super::beside_env(ctx, paths::CONNECTED)
        .map(|at| Hold::taken(&at))
        .transpose()
        .map_err(|why| why.to_string())
}

/// Find that `server`, the id of a connected one or none for the one lemonfiber runs, is still
/// what answers for `service`.
///
/// # Errors
///
/// Where it is another by now, one of them is taking the other's place, or the record cannot
/// be read.
pub(crate) fn unmoved(ctx: &Ctx, service: &str, server: Option<&str>) -> Result<(), String> {
    let connected = recorded(ctx)
        .map_err(|_| UNREAD.to_owned())?
        .filter(|connected| connected.service == service);
    let same = connected.as_ref().map(|one| one.server.id.as_str()) == server
        && connected.is_none_or(|connected| !connected.returning);
    if same {
        Ok(())
    } else {
        Err(CHANGED.to_owned())
    }
}

/// Take from the connected server's adapter whatever credential it holds for another server,
/// before anything is started in front of it.
///
/// # Errors
///
/// Where it holds one that could not be taken from it.
pub(crate) fn kept_apart(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let Some(connected) = recorded(ctx)? else {
        return Ok(());
    };
    let server = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .and_then(|manifest| super::hosted(ctx, &manifest));
    server.map_or(Ok(()), |server| {
        server
            .apart_from_others(ctx, &connected.server.id)
            .map_err(|why| {
                Box::new(crate::connecting::refusing::filler_silent(
                    server.name(),
                    Some(&why),
                ))
            })
    })
}

/// `name` written down once more in `begun`: at most twice, for what an earlier ask never
/// learned the outcome of and for the ask at hand.
pub(crate) fn begin(begun: &mut Vec<String>, name: &str) {
    if begun.iter().filter(|one| *one == name).count() < 2 {
        begun.push(name.to_owned());
    }
}

/// `name` taken out of `begun` once, its ask having come to an end that is known.
pub(crate) fn settle(begun: &mut Vec<String>, name: &str) {
    if let Some(at) = begun.iter().position(|one| one == name) {
        begun.remove(at);
    }
}

/// Said where another server took the place of the one something was meant for.
const CHANGED: &str = "another media server took the place of the one this was meant for, so \
                       nothing was asked of it";

#[cfg(test)]
mod tests;
