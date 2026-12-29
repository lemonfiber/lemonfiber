//! The request service's owner signed in through the media server as its administrator: on a
//! fresh request service, which that sign-in makes the owner of, and again where the
//! household moved to another media server.
//!
//! Each sign-in hands the request service the administrator's password, so each is followed
//! by a replacement of it, whatever it came to ([`super::owed`]). A sign-in at another media
//! server carries a password that server took just before, which proves it takes the one that
//! follows; where it takes none, nothing is handed over. A request service that is set up is
//! first asked whether its owner still has to sign in, and is handed no password where they
//! do not.

use lemonfiber_contract::capabilities::request::intake;

use super::{handing, owed, tokens, Ctx};
use crate::app::needing::Needed;
use crate::app::targets::{MediaServer, Pairing};
use crate::ports::service::{Credential, Endpoint, Failure, IdentitySource, Requests};
use crate::seed::{State, Wiring, IDENTITY};
use crate::wiring::{Filler, Fillers};

/// Whether a request service's owner still has to sign in.
const OWNER_DUE: Needed = Needed {
    capability: intake::CAPABILITY,
    major: intake::MAJOR,
    operation: "owner_due",
};

/// What a request service that is set up still needs for its owner.
enum Due {
    /// The administrator's password, to sign the owner in with; or it is too old to say.
    Password,
    /// No password.
    Nothing,
    /// It did not say, for this reason.
    Untold(Failure),
}

/// The request service signing its household in through a media server.
pub(super) struct SigningIn<'a> {
    /// The run it is done in.
    pub(super) ctx: &'a Ctx,
    /// Who fills what.
    pub(super) fillers: &'a Fillers,
    /// The media server.
    pub(super) server: &'a MediaServer,
    /// How other services sign the household in through it.
    pub(super) pairing: &'a Pairing,
    /// The request service, as the wiring names it.
    pub(super) asker: &'a Filler,
    /// The request service, asked over its contract.
    pub(super) requests: &'a dyn Requests,
    /// Whether the request gate answers for the server.
    pub(super) gate: bool,
}

/// What signing in came to.
pub(super) struct SignedIn {
    /// The identity itself.
    pub(super) identity: Wiring,
    /// What became of the administrator's password it was done with, where one was handed
    /// over or was owed another.
    pub(super) password: Option<Wiring>,
    /// Whether the household came from another media server.
    pub(super) moved: bool,
}

impl SignedIn {
    /// `identity`, with no password of lemonfiber's handed over for it.
    pub(super) const fn unowed(identity: Wiring) -> Self {
        Self {
            identity,
            password: None,
            moved: false,
        }
    }
}

impl SigningIn<'_> {
    /// Sign the household in, the administrator's password being `password`.
    pub(super) async fn done(&self, password: &str) -> SignedIn {
        let held = self.held().await;
        let from = held.as_ref().filter(|held| self.left(held)).cloned();
        let moved = from.is_some();
        if self.ctx.dry_run {
            return SignedIn {
                identity: self.rehearsed(password, from.as_ref()).await,
                password: None,
                moved,
            };
        }
        let resting = |state, password| SignedIn {
            identity: Wiring::settled(IDENTITY.to_owned(), state),
            password,
            moved,
        };
        let owing = owed::settled(self.ctx, self.server).await;
        if owing.as_ref().is_some_and(|one| !owed::done(one)) {
            return resting(self.withheld(), owing);
        }
        let fresh = match self.requests.initialized().await {
            Ok(initialized) => !initialized,
            Err(Failure::Unauthorised { .. }) => true,
            Err(failure) => return resting(crate::seed::unreached(&failure), owing),
        };
        // Set up and reaching no media server at all is how a move cut off part way leaves it.
        let moved = moved || (!fresh && held.as_ref().is_some_and(|held| held.host.is_empty()));
        let at = held
            .filter(|_| !fresh && !moved)
            .unwrap_or_else(|| self.at());
        if !fresh && !moved {
            match self.due(&at).await {
                Due::Password => {}
                Due::Nothing => return resting(self.unsigned(&at).await.state, owing),
                Due::Untold(failure) => return resting(self.untold(&failure), owing),
            }
        }
        if !fresh {
            let taken = owed::replaced(self.ctx, self.server).await;
            if !owed::done(&taken) {
                return resting(self.withheld(), Some(taken));
            }
        }
        if moved {
            if let Err(state) = self.pointed().await {
                return resting(state, None);
            }
        }
        if let Err(state) = owed::noted(self.ctx, self.server) {
            return resting(state, None);
        }
        let in_force = self.server.recorded_password(self.ctx);
        let mut identity = self
            .wired(in_force.as_deref().unwrap_or(password), &at)
            .await;
        if moved && identity.state == State::AlreadyWired {
            identity.state = State::Wired;
        }
        SignedIn {
            identity,
            password: Some(owed::replaced(self.ctx, self.server).await),
            moved,
        }
    }

    /// What signing in would come to, the household coming from the media server at `from`
    /// where it comes from another.
    async fn rehearsed(&self, password: &str, from: Option<&Endpoint>) -> Wiring {
        let mut identity = self.wired(password, &self.at()).await;
        if let (Some(from), State::AlreadyWired) = (from, &identity.state) {
            identity.state = State::WouldWire {
                yours: Some(crate::seed::reached_at(from)),
                ours: Some(crate::seed::reached_at(&self.at())),
            };
        }
        identity
    }

    /// The request service signed in through the server, which it reaches at `at`, with
    /// `password`, and its setup finished where it is not.
    async fn wired(&self, password: &str, at: &Endpoint) -> Wiring {
        crate::seed::wire_request_identity(
            self.requests,
            self.pairing.protocol.clone(),
            password,
            &format!("http://{}:{}{}", at.host, at.port, at.base),
            self.handing().as_ref(),
            self.ctx.dry_run,
        )
        .await
    }

    /// What the request service, set up and reaching the server at `at`, still needs for its
    /// owner. One declaring no minor that says so is taken to need the password.
    async fn due(&self, at: &Endpoint) -> Due {
        let speaker = self.fillers.fronting(self.asker).unwrap_or(self.asker);
        if !OWNER_DUE.reached_at(speaker.declares(intake::CAPABILITY, intake::MAJOR)) {
            return Due::Password;
        }
        match self.requests.owner_due(&self.unsigning(at)).await {
            Ok(true) => Due::Password,
            Ok(false) => Due::Nothing,
            Err(failure) => Due::Untold(failure),
        }
    }

    /// The server at `at` as the household's identity source, with no credential.
    fn unsigning(&self, at: &Endpoint) -> IdentitySource {
        IdentitySource {
            at: format!("http://{}:{}{}", at.host, at.port, at.base),
            protocol: self.pairing.protocol.clone(),
            credential: None,
            members_sign_in: true,
        }
    }

    /// The request service held to the server at `at` with no password handed over.
    async fn unsigned(&self, at: &Endpoint) -> Wiring {
        crate::seed::wire_request_source(
            self.requests,
            &self.unsigning(at),
            self.handing().as_ref(),
            self.ctx.dry_run,
        )
        .await
    }

    /// The sign-in not made, since the request service did not say whether it is needed.
    fn untold(&self, failure: &Failure) -> State {
        State::Skipped {
            reason: format!(
                "{} did not say whether its owner still has to sign in, so it was handed nothing: \
                 {failure}",
                self.asker.name
            ),
        }
    }

    /// The credential the request service reaches the server with after a sign-in.
    fn handing(&self) -> Box<dyn crate::seed::Handing + '_> {
        handing::handing(
            self.ctx,
            self.fillers,
            self.server,
            self.asker,
            self.requests,
            self.gate,
        )
    }

    /// Where the request service reaches the server: at the gate's route to it where the
    /// gate answers for it, and at the server's own address where it does not.
    fn at(&self) -> Endpoint {
        if self.gate {
            tokens::through_the_gate(self.server.id())
        } else {
            direct(self.pairing)
        }
    }

    /// Where the request service reaches its media server now, where it can say.
    async fn held(&self) -> Option<Endpoint> {
        Some(self.requests.media_server_link().await.ok()?.at)
    }

    /// Whether `held` is where the request service reaches a media server that is not this
    /// one. Behind the gate that is any address but the server's own; without it, only one of
    /// a media server installed here, since the operator may name the same server otherwise.
    fn left(&self, held: &Endpoint) -> bool {
        if held.host.is_empty() || *held == self.at() || *held == direct(self.pairing) {
            return false;
        }
        self.gate
            || super::left::others(self.fillers, self.server)
                .iter()
                .filter_map(|other| other.pairing.as_ref())
                .any(|pairing| *held == direct(pairing))
    }

    /// Point the request service at the server under a credential made for it there.
    async fn pointed(&self) -> Result<(), State> {
        let handing = self.handing();
        if let Some(Credential::ApiKey(key)) = handing.made().await? {
            let linked = self.requests.link_media_server(&self.at(), &key).await;
            let kept = handing.kept(linked.is_ok()).await;
            linked.map_err(|failure| crate::seed::unreached(&failure))?;
            kept?;
        }
        Ok(())
    }

    /// The sign-in not made, since the password it would hand over cannot be replaced.
    fn withheld(&self) -> State {
        State::Skipped {
            reason: format!(
                "{}'s administrator password could not be replaced, so {} was not signed in \
                 with it",
                self.server.name(),
                self.asker.name
            ),
        }
    }
}

/// Where the services beside a media server reach it itself.
fn direct(pairing: &Pairing) -> Endpoint {
    Endpoint {
        host: pairing.at.host.clone(),
        port: pairing.at.port,
        base: String::new(),
    }
}
