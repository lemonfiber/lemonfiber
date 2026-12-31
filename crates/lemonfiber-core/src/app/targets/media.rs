//! The media server: whatever fills the identity source the stack's request service asks
//! for.
//!
//! Every site that signs in to the media server, mints a key in it, routes to it or reads
//! the household from it asks here, so a plugin's server standing in for the bundled one
//! is reached on exactly the terms the bundled one was. **Its administrator's password is
//! its own.** lemonfiber mints one for whichever server fills the ask and keeps it under a
//! setting named for that server, so the stack's is never read for, or sent to, a
//! plugin's server, and a plugin's is never taken for the stack's.

use std::sync::Arc;

use lemonfiber_contract::adapter::{
    UPSTREAM_FILE, UPSTREAM_PASSWORD, UPSTREAM_SERVER, UPSTREAM_USERNAME,
};
use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::request::{gate, intake};
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::ports::filesystem::{Beneath, Readable};
use crate::ports::service::Protocol;
use crate::wiring::{Address, Filler, Fillers};

use super::connected;
use super::downloads::host_fillers;
use super::filled::{spoken, spoken_with, Spoken};
use super::layout::project_directory;
use super::secrets::recorded_secret;

/// What the request service asks the stack for: a service that answers, for the services
/// that ask, whether a person is who they say they are.
pub(crate) const IDENTITY: &str = source::CAPABILITY;

/// Where, and in which API, another service signs the household in through the media
/// server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pairing {
    /// The API it answers other services in.
    pub protocol: Protocol,
    /// Where the services beside it reach that API.
    pub at: Address,
    /// The majors of that API the stack supports.
    pub majors: Vec<u32>,
}

/// The service filling the identity source, as everything that reaches it needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MediaServer {
    /// The service asked over the identity source's contract, as the lookup resolved it.
    pub filler: Filler,
    /// The server a household watches on: the upstream [`Self::filler`] fronts, or that
    /// service itself where it fronts none. Its administrator is the one lemonfiber holds
    /// a password for, so a server moved in place keeps the password, the address and
    /// the routes it was set up with.
    pub served: Filler,
    /// Where and in which API another service signs the household in through it:
    /// nothing where it is an adapter whose upstream names no API it answers in.
    pub pairing: Option<Pairing>,
    /// The service that asks for it, which is the request service — nothing where that
    /// is a service its administrator's password may not be handed to.
    pub asked_by: Option<Filler>,
    /// The request service asking for it where its administrator's username and password
    /// cross to it only on a grant: a third-party plugin's service, granted or not.
    pub granting: Option<Filler>,
    /// The port the server publishes on the host, which an address handed to a person is
    /// built on.
    pub port: u16,
    /// The setting the administrator's password lemonfiber minted for the server is kept
    /// under.
    pub setting: String,
    /// Every API the request gate asks the identity source in, where its ask names any:
    /// the APIs it answers a route to the server in.
    pub gate_asks: Vec<Protocol>,
}

/// The request service among the services asking `filler` for an identity: the one
/// asked, itself or through the adapter in front of it, over `request.intake`; where
/// several are, the one `request.intake` settles on.
fn requesting<'a>(fillers: &'a Fillers, filler: &Filler) -> Option<&'a Filler> {
    let answering = |asker: &'a Filler| fillers.fronting(asker).unwrap_or(asker);
    let askers: Vec<&Filler> = fillers
        .asks()
        .iter()
        .filter(|ask| {
            ask.capability == IDENTITY && ask.fillers.iter().any(|one| one.id == filler.id)
        })
        .filter_map(|ask| fillers.service(&ask.by))
        .filter(|asker| answering(asker).contracted(intake::CAPABILITY, intake::MAJOR))
        .collect();
    let settled = super::opening::request_service(fillers);
    askers
        .iter()
        .copied()
        .find(|asker| settled.is_some_and(|one| one.id == answering(asker).id))
        .or_else(|| askers.first().copied())
}

/// What is said of a server the operator runs that has not let lemonfiber in.
pub(crate) const NOT_LET_IN: &str = "has not let lemonfiber in yet";

impl MediaServer {
    /// Whatever fills the identity source, where one service alone does, it speaks the
    /// identity source's contract, the server it serves publishes a port on the host,
    /// and a setting can be kept for that server's administrator.
    ///
    /// Where the stack asks for an identity, the server is what that ask settles on. A
    /// stack where nothing asks — one whose household watches and does not ask — still
    /// has a media server: the one service here serving identity, with nobody asking for
    /// it and so nobody it is handed to.
    ///
    /// Nothing otherwise: a contest the stack has not settled, a filler speaking no
    /// contract and one whose administrator's setting would land on another's are each
    /// nothing to sign in to rather than something to guess at.
    #[must_use]
    pub(crate) fn of(fillers: &Fillers) -> Option<Self> {
        let (filler, _) = fillers.filling(IDENTITY)?;
        let mut server = Self::at(fillers, filler)?;
        let asker = requesting(fillers, filler);
        server.granting = asker
            .filter(|asker| !crate::wiring::crosses(filler.holder(), asker.holder()))
            .cloned();
        server.asked_by = asker
            .filter(|asker| server.granting.is_none() || server.granted_to(asker))
            .cloned();
        Some(server)
    }

    /// `filler` as a media server nothing asks for, where it speaks the identity source's
    /// contract, the server it serves publishes a port on the host, and a setting can be
    /// kept for that server's administrator: what a service linked to one server by name
    /// acts on.
    #[must_use]
    pub(crate) fn at(fillers: &Fillers, filler: &Filler) -> Option<Self> {
        if !filler.contracted(source::CAPABILITY, source::MAJOR) {
            return None;
        }
        let served = fillers.fronted_by(filler).unwrap_or(filler);
        Some(Self {
            asked_by: None,
            granting: None,
            port: served.published?,
            setting: match served.operated {
                Some(_) => crate::config::CONNECTED_SERVER_PASSWORD_KEY.to_owned(),
                None => fillers.setting(served, crate::config::ADMIN_PASSWORD_SUFFIX)?,
            },
            pairing: upstream_pairing(fillers, filler),
            gate_asks: gate_asks(fillers),
            served: served.clone(),
            filler: filler.clone(),
        })
    }

    /// Whether the operator granted `asker`'s plugin the setting this server's
    /// administrator's password is kept under, as this server's.
    fn granted_to(&self, asker: &Filler) -> bool {
        crate::wiring::granted(asker, &self.setting, &self.served)
    }

    /// The plugin of the request service its administrator's username and password are
    /// withheld from for want of a grant: what the seed reports `not-granted`.
    #[must_use]
    pub(crate) fn withheld(&self) -> Option<&str> {
        self.granting
            .as_ref()
            .filter(|_| self.asked_by.is_none())?
            .brought_by()
    }

    /// The server's id, which names its container and the request gate's route to it.
    #[must_use]
    pub(crate) fn id(&self) -> &str {
        &self.served.id
    }

    /// The name of the account lemonfiber administers the server as: the one it made there
    /// where the operator runs the server, none until it is let in, and the one it sets the
    /// server up with otherwise.
    #[must_use]
    pub(crate) fn administrator(&self) -> Option<&str> {
        match &self.served.operated {
            Some(operated) => operated.account.as_deref(),
            None => Some(crate::config::MEDIA_SERVER_ADMIN_USER),
        }
    }

    /// What the server is called in front of an operator.
    #[must_use]
    pub(crate) fn name(&self) -> &str {
        &self.served.name
    }

    /// The plugin that brought this server, or nothing where the stack ships it.
    #[must_use]
    pub(crate) fn brought_by(&self) -> Option<&str> {
        self.filler.brought_by()
    }

    /// Whether the request gate answers a route for it: where the gate asks the identity
    /// source in the API other services sign the household in through it in.
    #[must_use]
    pub(crate) fn gates(&self) -> bool {
        self.gated().is_some()
    }

    /// Where the request gate's route for it reaches, where the gate asks the identity
    /// source in the API other services sign the household in through it in.
    #[must_use]
    pub(crate) fn gated(&self) -> Option<&Pairing> {
        self.pairing
            .as_ref()
            .filter(|pairing| self.gate_asks.contains(&pairing.protocol))
    }

    /// Whether the server is claimed over `owner.claim`, against an account its adapter
    /// signs in as itself, so lemonfiber holds no administrator's password for it.
    #[must_use]
    pub(crate) fn claimed(&self) -> bool {
        self.filler.contracted(claim::CAPABILITY, claim::MAJOR)
    }

    /// Whether the request gate's route for it is answered in Plex's own API: where the
    /// API the gate reaches it in is Plex's.
    #[must_use]
    pub(crate) fn plex(&self) -> bool {
        self.gated()
            .is_some_and(|pairing| pairing.protocol.0 == crate::plex_link::API)
    }

    /// The server over `owner.claim`, as who claimed it is read: nothing where it cannot
    /// be asked over it.
    pub(crate) async fn owning(&self, ctx: &Ctx) -> Option<claim::Adapter> {
        match Box::pin(spoken(ctx, &self.filler, claim::CAPABILITY, claim::MAJOR)).await {
            Spoken::Over(adapter) => Some(claim::Adapter(adapter)),
            Spoken::Unanswered | Spoken::Not => None,
        }
    }

    /// Whether a rehearsal stands where the identity step mints this server's
    /// administrator's password: any server not claimed over `owner.claim`.
    #[must_use]
    pub(crate) fn would_mint(&self, ctx: &Ctx) -> bool {
        ctx.dry_run && !self.claimed()
    }

    /// The administrator's password lemonfiber recorded for this server.
    #[must_use]
    pub(crate) fn recorded_password(&self, ctx: &Ctx) -> Option<String> {
        recorded_secret(ctx, &self.setting)
    }

    /// The administrator's credential written where the server's adapter reads its
    /// upstream's, beside its key and readable by the operator alone.
    ///
    /// # Errors
    ///
    /// Why the adapter's configuration would not take it, in words; where the server has not
    /// let lemonfiber in, which has no account there; and where another server than this one
    /// stands behind the adapter by now, or is taking its place.
    pub(crate) fn hand_upstream(&self, ctx: &Ctx, password: &str) -> Result<(), String> {
        let administrator = self
            .administrator()
            .ok_or_else(|| format!("{} {NOT_LET_IN}", self.name()))?;
        let mut credential = serde_json::json!({
            UPSTREAM_USERNAME: administrator,
            UPSTREAM_PASSWORD: password,
        });
        let server = self.served.operated.as_ref().map(|one| one.server.as_str());
        if let Some((server, fields)) = server.zip(credential.as_object_mut()) {
            fields.insert(UPSTREAM_SERVER.to_owned(), server.into());
        }
        let _still = connected::still(ctx)?;
        connected::unmoved(ctx, self.id(), server)?;
        self.write_upstream(ctx, &credential)
    }

    /// Whatever credential the server's adapter reads as its upstream's taken from it, so it
    /// signs in nowhere until it is handed another, and then only at the server `server` names.
    /// Asked by whoever holds the record of the connection [`connected::still`].
    ///
    /// # Errors
    ///
    /// Why the adapter's configuration would not take it, in words.
    pub(crate) fn withhold_upstream(&self, ctx: &Ctx, server: &str) -> Result<(), String> {
        self.write_upstream(ctx, &serde_json::json!({ UPSTREAM_SERVER: server }))
    }

    /// [`Self::withhold_upstream`], where the adapter holds a credential for another server
    /// than the one `server` names, or for none it names.
    ///
    /// # Errors
    ///
    /// As [`Self::withhold_upstream`], and where the record could not be held still.
    pub(crate) fn apart_from_others(&self, ctx: &Ctx, server: &str) -> Result<(), String> {
        let _still = connected::still(ctx)?;
        let Some(configuration) = self.filler.confined_to.as_deref() else {
            return Ok(());
        };
        let held = ctx
            .seams
            .confined
            .read(&configuration.join(UPSTREAM_FILE), configuration);
        let named = match held {
            Beneath::Absent => return Ok(()),
            Beneath::Read(text) => serde_json::from_str::<serde_json::Value>(&text).ok(),
            Beneath::Escaped => None,
        };
        let of_that_server = named.is_some_and(|held| {
            held.get(UPSTREAM_SERVER)
                .and_then(serde_json::Value::as_str)
                == Some(server)
        });
        if of_that_server {
            Ok(())
        } else {
            self.withhold_upstream(ctx, server)
        }
    }

    /// `credential` written where the server's adapter reads its upstream's.
    fn write_upstream(&self, ctx: &Ctx, credential: &serde_json::Value) -> Result<(), String> {
        let configuration = self.filler.confined_to.as_deref().ok_or_else(|| {
            format!(
                "{} has no configuration on this machine to hold its upstream's credential",
                self.name()
            )
        })?;
        ctx.seams
            .confined
            .replaced(
                &configuration.join(UPSTREAM_FILE),
                configuration,
                credential.to_string().as_bytes(),
                Readable::Private,
            )
            .map_err(|fault| fault.message)
    }

    /// The server over `identity.source`, as its first run is driven and its household is
    /// read: nothing where it cannot be asked over it.
    pub(crate) async fn identifying(&self, ctx: &Ctx) -> Option<Arc<dyn source::Fills>> {
        let contract = (source::CAPABILITY, source::MAJOR);
        let setting = Some(self.setting.as_str());
        match Box::pin(spoken_with(ctx, &self.filler, contract, setting)).await {
            Spoken::Over(adapter) => Some(Arc::new(source::Adapter(adapter))),
            Spoken::Unanswered | Spoken::Not => None,
        }
    }

    /// The server as its administrator, over `media.serve`: nothing where it cannot be
    /// asked over it.
    pub(crate) async fn administering(&self, ctx: &Ctx) -> Option<Arc<dyn serve::Fills>> {
        super::filled::asked_to_serve_with(ctx, &self.filler, Some(&self.setting)).await
    }

    /// Whether the adapter in front of the media server says its upstream answers; not
    /// where it cannot be asked over its contract.
    pub(crate) async fn ready(&self, ctx: &Ctx) -> bool {
        match Box::pin(spoken(ctx, &self.filler, serve::CAPABILITY, serve::MAJOR)).await {
            Spoken::Over(adapter) => adapter.ready().await.unwrap_or(false),
            Spoken::Unanswered | Spoken::Not => false,
        }
    }
}

/// Every API the service filling `request.gate` asks the identity source in, where its
/// ask names any.
fn gate_asks(fillers: &Fillers) -> Vec<Protocol> {
    let Some((gate, _)) = fillers.filling(gate::CAPABILITY) else {
        return Vec::new();
    };
    fillers
        .asks()
        .iter()
        .find(|ask| ask.capability == IDENTITY && ask.by == gate.id)
        .and_then(|ask| ask.native.as_ref())
        .map(|apis| apis.names().iter().cloned().map(Protocol).collect())
        .unwrap_or_default()
}

/// Where the upstream the adapter `filler` fronts answers the services beside it, in the
/// API it names: nothing where it names none, answers nowhere, or is not a service of the
/// adapter's own plugin, which the administrator's password handed to a request service
/// to reach it would otherwise leave for.
fn upstream_pairing(fillers: &Fillers, filler: &Filler) -> Option<Pairing> {
    let upstream = fillers.fronted_by(filler)?;
    Some(Pairing {
        protocol: Protocol(upstream.native.clone()?),
        at: upstream.address.clone()?,
        majors: upstream.majors.clone(),
    })
}

/// The media server as a read from the host finds it: the stack's services and every
/// installed plugin's, with the stack written where the settings say.
#[must_use]
pub(crate) fn hosted(ctx: &Ctx, manifest: &Manifest) -> Option<MediaServer> {
    MediaServer::of(&fillers_here(ctx, manifest))
}

/// The host outside the stack that holds the household's accounts, where the media server's
/// plugin names one: nobody's password is set or read here then, and an invitation is a share
/// with the account somebody has there.
#[must_use]
pub(crate) fn accounts_at(ctx: &Ctx, manifest: &Manifest) -> Option<String> {
    let fillers = fillers_here(ctx, manifest);
    let (filler, _) = fillers.filling(IDENTITY)?;
    filler.accounts_at.clone()
}

/// [`accounts_at`] of the stack written to disk.
#[must_use]
pub(crate) fn accounts_outside(ctx: &Ctx) -> Option<String> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    accounts_at(ctx, &manifest)
}

/// The stack's services and every installed plugin's, with the stack written where the
/// settings say.
#[must_use]
pub(crate) fn fillers_here(ctx: &Ctx, manifest: &Manifest) -> Fillers {
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    host_fillers(ctx, manifest, project.as_deref())
}

#[cfg(test)]
mod tests;
