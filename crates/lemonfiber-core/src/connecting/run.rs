//! Connecting the operator's own media server: proved, agreed to, let in and used.
//!
//! Before the yes nothing changes anywhere. After it the record of the connection is written
//! first, so whatever is cut off afterwards is found again; then the line stands in the
//! server's place, and its owner lets lemonfiber in, by a code they approve there or by
//! signing in once. That makes the one account lemonfiber has there, and everything else goes
//! through it. One nobody let in is disconnected at once, which leaves nothing there and
//! starts the server lemonfiber runs again.

mod folders;
mod leaving;
mod letting_in;
mod moving;

pub(crate) use folders::folders;
pub(crate) use leaving::resumed;

use lemonfiber_contract::capabilities::server::connect;

use super::address::Address;
use super::proving::{proved, Given, Place, Proved};
use super::refusing::{self, unusable};
use crate::app::targets::connected::{recorded, Code, Connected, Server};
use crate::app::targets::{self, MediaServer, Spoken};
use crate::app::{record, Connecting, Ctx, Owning};
use crate::config::paths::CONNECTED;
use crate::error::{Diagnose, Problem};
use crate::instant::Instant;
use crate::line::asking::is_sha256;
use crate::line::Line;
use crate::model::{ConnectedServer, ConnectionMaking, ConnectionReport, ConnectionStanding};
use crate::ports::service::{Connecting as _, Guessing};
use lemonfiber_manifest::container::Own;

/// What the name of lemonfiber's own account there starts with, its mark after it.
const ACCOUNT: &str = "lemonfiber";

/// How many characters the mark of this stack holds.
const MARK: usize = 6;

/// What a claim on the stack says it is held for.
const DOING: &str = "connecting your media server";

/// Read, connect, move, let in, ask about the folders of or disconnect the operator's own media server.
///
/// # Errors
///
/// Why it is refused. Before the operator agreed, everything is as it was.
pub(crate) async fn owning(ctx: &Ctx, asked: &Owning) -> Result<ConnectionReport, Box<Problem>> {
    match asked {
        Owning::Read => folders::reading(ctx).await,
        Owning::Connect(connecting) => connected(ctx, connecting).await,
        Owning::Move(moving) => moving::moved(ctx, moving).await,
        Owning::LetIn(signing_in) => letting_in::let_in(ctx, signing_in.as_ref()).await,
        Owning::Folder(there) => folders::known_as(ctx, there).await,
        Owning::Disconnect(leaving) => leaving::disconnected(ctx, leaving).await,
    }
}

/// How the one connected stands.
fn read(ctx: &Ctx) -> Result<ConnectionReport, Box<Problem>> {
    let Some(connected) = recorded(ctx)? else {
        return Ok(none());
    };
    let now = Instant::of(ctx.seams.clock.now());
    let lapsed =
        connected.account.is_none() && connected.code.as_ref().is_some_and(|code| code.ends <= now);
    let report = standing(&connected);
    Ok(if lapsed {
        ConnectionReport {
            standing: ConnectionStanding::Lapsed,
            code: None,
            code_ends: None,
            ..report
        }
    } else {
        report
    })
}

/// That none is connected.
const fn none() -> ConnectionReport {
    ConnectionReport {
        rehearsed: false,
        standing: ConnectionStanding::None,
        server: None,
        makes: Vec::new(),
        reads: Vec::new(),
        folders: Vec::new(),
        replaces: None,
        guessing: None,
        guessing_said: None,
        code: None,
        code_ends: None,
        agreement: None,
        leaving: None,
        unwired: 0,
    }
}

/// How `connected` stands by its record alone.
fn standing(connected: &Connected) -> ConnectionReport {
    ConnectionReport {
        standing: if connected.account.is_some() {
            ConnectionStanding::Connected
        } else {
            ConnectionStanding::Waiting
        },
        server: Some(ConnectedServer {
            name: connected.server.name.clone(),
            version: connected.server.version.clone(),
            address: connected.address.clone(),
            household: connected.household.clone(),
            certificate: connected.line.certificate_sha256.clone(),
            on_this_machine: !connected.line.this_machine.is_empty(),
        }),
        makes: makes(connected),
        code: connected.code.as_ref().map(|code| code.code.clone()),
        code_ends: connected.code.as_ref().map(|code| code.ends),
        ..none()
    }
}

/// Everything lemonfiber makes at `connected`.
fn makes(connected: &Connected) -> Vec<ConnectionMaking> {
    let name = connected
        .account
        .as_ref()
        .map_or_else(|| named(&connected.mark, 0), |account| account.name.clone());
    vec![
        ConnectionMaking::Account { name },
        ConnectionMaking::Keys {
            ending: connected.mark.clone(),
        },
        ConnectionMaking::People,
        ConnectionMaking::Library,
    ]
}

/// The name of lemonfiber's own account in the stack of `mark`, the ones before `nth` taken.
fn named(mark: &str, nth: usize) -> String {
    match nth {
        0 => format!("{ACCOUNT}-{mark}"),
        _ => format!("{ACCOUNT}-{mark}-{}", nth + 1),
    }
}

/// The media server here, and what its manifest says it takes of the operator's own.
struct Candidate {
    server: MediaServer,
    own: Own,
}

impl Candidate {
    /// The one here, as the record of a connection stands now.
    fn here(ctx: &Ctx) -> Result<Self, Box<Problem>> {
        let manifest = ctx
            .stack
            .checked_manifest(ctx.today())
            .map_err(|why| Box::new(why.problem()))?;
        let server = targets::hosted(ctx, &manifest);
        let own = server.as_ref().and_then(|one| one.served.own.clone());
        server
            .zip(own)
            .map(|(server, own)| Self { server, own })
            .ok_or_else(|| Box::new(refusing::not_offered()))
    }

    /// Its filler, asked over `server.connect`.
    async fn asked(&self, ctx: &Ctx) -> Result<connect::Adapter, Box<Problem>> {
        let filler = &self.server.filler;
        match targets::spoken(ctx, filler, connect::CAPABILITY, connect::MAJOR).await {
            Spoken::Over(adapter) => Ok(connect::Adapter(adapter)),
            Spoken::Unanswered | Spoken::Not => {
                Err(Box::new(refusing::filler_silent(self.server.name(), None)))
            }
        }
    }

    /// The refusal of what its filler could not do for `failure`.
    fn silent(&self, failure: &crate::ports::service::Failure) -> Box<Problem> {
        Box::new(refusing::filler_silent(
            self.server.name(),
            Some(&failure.to_string()),
        ))
    }

    /// The refusal where its filler's configuration would not take what it signs in with.
    fn unwritten(&self, why: &str) -> Box<Problem> {
        Box::new(refusing::filler_silent(self.server.name(), Some(why)))
    }

    /// The services a change of who runs the server starts again.
    fn services(&self) -> Vec<String> {
        let mut services = vec![self.server.id().to_owned()];
        if self.server.filler.id != self.server.id() {
            services.push(self.server.filler.id.clone());
        }
        services
    }
}

/// Prove the server `asked` names, and connect it where the operator agreed.
async fn connected(ctx: &Ctx, asked: &Connecting) -> Result<ConnectionReport, Box<Problem>> {
    if let Some(connected) = recorded(ctx)? {
        return Err(Box::new(refusing::already(&connected.server.name)));
    }
    let candidate = Candidate::here(ctx)?;
    let given = given(asked)?;
    let proved = proved(ctx, &candidate.own, &given).await?;
    let adapter = candidate.asked(ctx).await?;
    if adapter
        .who()
        .await
        .is_ok_and(|ours| ours.id == proved.stated.id)
    {
        return Err(Box::new(refusing::our_own(given.address.as_str())));
    }
    unused(ctx).await?;
    let guessing = adapter
        .guessing(&proved.stated.version)
        .await
        .map_err(|failure| candidate.silent(&failure))?;
    let answered = asked.agreement.as_deref();
    let mark = answered.and_then(marked).map_or_else(|| drawn(ctx), Ok)?;
    let record = begun(ctx, &candidate, (&given, &proved), mark).await?;
    let offer = offer(&record, guessing);
    let offered = ConnectionReport {
        standing: ConnectionStanding::Offered,
        reads: folders::READS.map(str::to_owned).to_vec(),
        replaces: Some(candidate.server.name().to_owned()),
        guessing: Some(guessing),
        guessing_said: Some(guessing_said(guessing).to_owned()),
        agreement: Some(offer.clone()),
        ..standing(&record)
    };
    if answered.is_some_and(|name| name != offer) {
        return Err(Box::new(refusing::offer_moved(&offer)));
    }
    if ctx.dry_run || answered.is_none() {
        return Ok(offered);
    }
    record::keep(
        targets::beside_env(ctx, CONNECTED).as_deref(),
        &Some(record.clone()),
    )?;
    match stood(ctx, &candidate, &record).await {
        Ok(code) => Ok(ConnectionReport {
            guessing: Some(guessing),
            guessing_said: Some(guessing_said(guessing).to_owned()),
            ..standing(&Connected { code, ..record })
        }),
        Err(why) => {
            let _ = left(ctx, &candidate).await;
            Err(why)
        }
    }
}

/// Find that the request service was never set up, so it knows nobody of another media server.
async fn unused(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(why.problem()))?;
    let fillers = targets::fillers_here(ctx, &manifest);
    let Some(filler) = targets::request_service(&fillers) else {
        return Ok(());
    };
    let answered = match targets::requests_as_owner(ctx, filler).await {
        Some(requests) => requests.initialized().await.ok(),
        None => None,
    };
    match answered {
        Some(false) => Ok(()),
        Some(true) => Err(Box::new(refusing::requests_in_use(&filler.name))),
        None => Err(Box::new(refusing::requests_unread(&filler.name))),
    }
}

/// A mark for this stack, drawn at random.
fn drawn(ctx: &Ctx) -> Result<String, Box<Problem>> {
    crate::secret::generate(ctx.seams.random.as_ref())
        .map(|drawn| drawn.chars().take(MARK).collect())
        .ok_or_else(|| Box::new(refusing::no_randomness()))
}

/// The mark the offer called `name` carries, where it carries one.
fn marked(name: &str) -> Option<String> {
    let (mark, _) = name.split_once('-')?;
    let drawn = mark.len() == MARK && mark.bytes().all(|digit| digit.is_ascii_hexdigit());
    drawn.then(|| mark.to_ascii_lowercase())
}

/// The name of the offer to connect as `record` says, of a server that does `guessing` with
/// wrong passwords: the mark, and a digest over everything the operator read.
fn offer(record: &Connected, guessing: Guessing) -> String {
    let certificate = record.line.certificate_sha256.as_deref();
    crate::agreement::joined(&[
        record.mark.clone(),
        crate::agreement::sealed(&[
            &record.mark,
            &record.service,
            &record.server.id,
            &record.server.name,
            &record.server.version,
            &record.address,
            record.household.as_deref().unwrap_or_default(),
            certificate.unwrap_or_default(),
            guessing_said(guessing),
            folders::READS[0],
            folders::READS[1],
        ]),
    ])
}

/// What `asked` gives to be proved.
fn given(asked: &Connecting) -> Result<Given, Box<Problem>> {
    let read = |text: &str| Address::read(text).map_err(|why| Box::new(unusable(why, text)));
    let certificate = asked
        .certificate
        .as_deref()
        .map(|text| text.trim().to_ascii_lowercase().replace(':', ""));
    if let Some(unread) = certificate.as_deref().filter(|text| !is_sha256(text)) {
        return Err(Box::new(refusing::not_a_digest(unread)));
    }
    Ok(Given {
        address: read(&asked.address)?,
        household: asked.household.as_deref().map(read).transpose()?,
        certificate,
    })
}

/// The record a connection to the server `proved` at `given` starts with.
async fn begun(
    ctx: &Ctx,
    candidate: &Candidate,
    (given, proved): (&Given, &Proved),
    mark: String,
) -> Result<Connected, Box<Problem>> {
    let ports = candidate
        .server
        .administering(ctx)
        .await
        .ok_or_else(|| Box::new(refusing::filler_silent(candidate.server.name(), None)))?
        .declared()
        .await
        .map_err(|failure| candidate.silent(&failure))?
        .ports;
    let tls_port = ports
        .internal_tls
        .ok_or_else(|| Box::new(refusing::not_offered()))?;
    Ok(Connected {
        service: candidate.server.id().to_owned(),
        mark,
        server: Server {
            id: proved.stated.id.clone(),
            name: proved.stated.name.clone(),
            version: proved.stated.version.clone(),
        },
        address: given.address.as_str().to_owned(),
        household: given
            .household
            .as_ref()
            .map(|address| address.as_str().to_owned()),
        account: None,
        line: Line {
            address: given.address.as_str().to_owned(),
            certificate_sha256: given.certificate.clone(),
            this_machine: proved.this_machine.into_iter().collect(),
            port: ports.upstream,
            tls_port,
        },
        keys: Vec::new(),
        minting: Vec::new(),
        people: Vec::new(),
        inviting: Vec::new(),
        leaving: None,
        code: None,
    })
}

/// Stand the line in the server's place, find that the one behind it is the one `record`
/// names, and ask it for a code, where it offers one.
async fn stood(
    ctx: &Ctx,
    candidate: &Candidate,
    record: &Connected,
) -> Result<Option<Code>, Box<Problem>> {
    let connected = Candidate::here(ctx)?;
    connected
        .server
        .withhold_upstream(ctx)
        .map_err(|why| connected.unwritten(&why))?;
    let adapter = reached(ctx, candidate, record).await?;
    coded(ctx, candidate, &adapter).await
}

/// Ask for a code the server's owner can approve, and write it down with when it ends.
async fn coded(
    ctx: &Ctx,
    candidate: &Candidate,
    adapter: &connect::Adapter,
) -> Result<Option<Code>, Box<Problem>> {
    let now = Instant::of(ctx.seams.clock.now());
    let code = adapter
        .ask_in()
        .await
        .map_err(|failure| candidate.silent(&failure))?
        .map(|asked| Code {
            code: asked.code,
            ends: now.later(asked.lasts_s.into()),
        });
    record::changed::<Option<Connected>>(ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            connected.code.clone_from(&code);
        }
    })?;
    Ok(code)
}

/// Start the line as it is recorded, and the filler once it answers for the one server
/// `record` names, within the time a service starting again is given.
async fn reached(
    ctx: &Ctx,
    candidate: &Candidate,
    record: &Connected,
) -> Result<connect::Adapter, Box<Problem>> {
    started(ctx, candidate).await?;
    crate::patience::RESTART
        .until(
            || answering(ctx, candidate, record),
            |answer| !matches!(answer, Err(Late(_))),
        )
        .await
        .map_err(|Late(why)| why)?
}

/// Why the filler does not answer for the server yet.
struct Late(Box<Problem>);

/// The filler of a server just put in place, once it answers for the one `record` names.
async fn answering(
    ctx: &Ctx,
    candidate: &Candidate,
    record: &Connected,
) -> Result<Result<connect::Adapter, Box<Problem>>, Late> {
    let adapter = candidate.asked(ctx).await.map_err(Late)?;
    match adapter.who().await {
        Err(failure) => Err(Late(candidate.silent(&failure))),
        Ok(answer) if answer.id == record.server.id && !answer.set_up => {
            Ok(Err(Box::new(refusing::not_set_up(&record.address))))
        }
        Ok(answer) if answer.id == record.server.id => Ok(Ok(adapter)),
        Ok(_) => Ok(Err(Box::new(refusing::another(
            Place::Inside,
            &record.address,
        )))),
    }
}

/// Find that the server the filler reaches answers with the id in `record`.
async fn same(
    candidate: &Candidate,
    adapter: &connect::Adapter,
    record: &Connected,
) -> Result<(), Box<Problem>> {
    let answering = adapter
        .who()
        .await
        .map_err(|failure| candidate.silent(&failure))?;
    if answering.id == record.server.id {
        Ok(())
    } else {
        Err(Box::new(refusing::another(Place::Inside, &record.address)))
    }
}

/// Start the services whose entries a change of who runs the server changes.
async fn started(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    let claim = crate::app::engine::claimed(ctx, DOING).await?;
    let started = crate::app::engine::started_alone(ctx, &candidate.services()).await;
    crate::app::engine::released(claim).await;
    match started? {
        (true, _) => Ok(()),
        (false, _) => Err(Box::new(refusing::not_standing(candidate.server.name()))),
    }
}

/// Forget the connection nobody let in, and start the server lemonfiber runs again.
async fn left(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    record::keep(
        targets::beside_env(ctx, CONNECTED).as_deref(),
        &None::<Connected>,
    )?;
    let ours = Candidate::here(ctx)?;
    if let Some(password) = ours.server.recorded_password(ctx) {
        ours.server
            .hand_upstream(ctx, &password)
            .map_err(|why| ours.unwritten(&why))?;
    }
    started(ctx, candidate).await
}

/// What is said of a release that does `guessing` with somebody who keeps trying passwords.
#[must_use]
const fn guessing_said(guessing: Guessing) -> &'static str {
    match guessing {
        Guessing::LocksNone => {
            "This version doesn't stop somebody who keeps guessing passwords. Use long passwords \
             there."
        }
        Guessing::LocksWhereSet => {
            "This version only stops somebody who keeps guessing passwords for people it was \
             switched on for. Use long passwords there."
        }
        Guessing::NotKnown => {
            "It isn't known whether this version stops somebody who keeps guessing passwords. \
             Use long passwords there."
        }
    }
}

#[cfg(test)]
mod tests;
