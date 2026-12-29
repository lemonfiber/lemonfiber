//! The context a command runs against: the capabilities it reaches the outside
//! world through, and what the operator chose.
//!
//! Everything a [`super::dispatch`] needs that is not part of the command itself
//! lives here — the ports held as `Arc<dyn …>` so a test can hand a command a fake
//! world, and the settings and environment the surface resolved. Whether a run is
//! a rehearsal is a field, not a second code path, so there is no parallel
//! implementation to fall out of step.

use std::sync::Arc;
use std::time::Duration;

use crate::archive::Archiving;
use crate::config::{Reaching, Settings};
use crate::platform::Environment;
use crate::ports::asking::{Asking, Nobody};
use crate::ports::docker::{Images, Locations};
use crate::ports::filesystem::{Eraser, Storage, Volume};
use crate::ports::hosting::Host;
use crate::ports::http::Http;
use crate::ports::machine::{Running, Started, Supply};
use crate::ports::narration::Silent;
use crate::ports::network::Site;
use crate::ports::nntp::Nntp;
use crate::ports::occupancy::Occupancy;
use crate::ports::random::Random;
use crate::ports::seams::Seams;
use crate::ports::{FileSystem, Narrator};
use crate::stack::Source;
use crate::validate::{Live, Validator};
use crate::walkthrough::{Narrator as Stepwise, Unheard};

mod acting;
mod afresh;
mod asker;
pub(crate) use afresh::Wakes;
pub use asker::Asker;
mod machine;
mod moment;
pub(crate) use moment::instant;

/// Everything a command needs that is not part of the command itself.
///
/// Cloned where one request asks for a rehearsal of what another surface runs for
/// real: the copy shares every port and differs only in what it was asked to do.
#[derive(Clone)]
pub struct Ctx {
    /// Whether to report what would happen and change nothing.
    pub dry_run: bool,
    /// Whether this run takes the stack from whatever already claimed it.
    pub force: bool,
    /// Every part this run installs, as each is recorded once it is.
    pub coming: Arc<Vec<crate::plugin::Installed>>,
    /// Whether a plugin's install or update here is one part of a larger act.
    pub parted: bool,
    /// Every port the run reaches the world through, as the surface handed them.
    ///
    /// One bundle rather than a field each: a command reaches the port it needs as
    /// `ctx.seams.http`, and a context holds the world apart from what the operator
    /// chose and how the run behaves.
    pub seams: Seams,
    /// How this machine is asked where it is, for the one answer that is an
    /// address rather than a state: what to hand somebody who lives here.
    ///
    /// A port because both halves of that answer — what this machine is called and
    /// which address a device in the same house reaches it at — are facts about
    /// one particular machine, so a test written against the real ones would pass
    /// where it was written and nowhere else.
    pub site: Arc<dyn Site>,
    /// How this machine is asked when it last started.
    ///
    /// A port beside [`Self::site`] and for the same reason: it is a fact about one
    /// particular machine at one particular moment, so a test written against the
    /// real one would pass where it was written and nowhere else. It is what lets a
    /// run tell "this machine has restarted since I last looked" from "it has not",
    /// which nothing in this workspace could say before.
    pub started: Arc<dyn Started>,
    /// How this machine is asked where its power is coming from.
    ///
    /// Beside the one above, built over the same runner, and read by exactly one
    /// decision: whether a start nobody asked for should happen while a laptop is on
    /// its battery. A media stack started on battery empties one in an afternoon,
    /// which is a thing to have chosen rather than a thing to discover.
    pub power: Arc<dyn Supply>,
    /// How this machine is asked whether a process is still running.
    ///
    /// Beside the two above and built over the same runner, for the claim a lifecycle
    /// operation holds on the stack: a run that was killed holding it has left nothing
    /// to wait for, and only the machine can say that it has gone.
    pub running: Arc<dyn Running>,
    /// How a credential is proven against the service it authenticates to.
    ///
    /// A port because setup proves one the moment it is entered, on every surface:
    /// a browser submitting an indexer key gets the same live test a terminal run
    /// gives it, and neither is trusted to say for itself that a key works.
    pub validator: Arc<dyn Validator>,
    /// Where a wait says what it is waiting for, for the surface to render.
    ///
    /// A port for the same reason printing is not done here: the core has no
    /// terminal, and a wait that reached for one would be a wait only the command
    /// line could have. A run whose surface is not listening holds a narrator that
    /// says nothing, so there is no second code path for the case where nobody is.
    pub narrator: Arc<dyn Narrator>,
    /// What this run said once already, which is not said again.
    pub said: Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>,
    /// Where a walk says what it has just done, for the surface to render.
    ///
    /// Beside the narrator rather than the same port, because the two carry
    /// different things: a wait says one sentence, and a walk says a step, a
    /// phrase and the evidence for it. Rendering the step into a sentence here
    /// would put the walk's words in the core and the terminal's copy of them in
    /// the binary, which is two accounts of one run.
    pub steps: Arc<dyn Stepwise>,
    /// Where an act asks the operator for a value only they have.
    ///
    /// Nobody, unless a surface with a person at a keyboard says otherwise: a run for a
    /// script or a client refuses naming what it needed rather than waiting on an
    /// answer nobody will type.
    pub asking: Arc<dyn Asking>,
    /// How long starting waits for services to settle before giving up.
    ///
    /// A knob rather than a constant because it is a policy: an operator on a
    /// slow disk needs longer than the default, and a test needs none at all.
    pub patience: Duration,
    /// Which stack is being operated.
    pub stack: Source,
    /// What the operator chose.
    pub settings: Settings,
    /// Where the settings are read again from as each command begins, where they are.
    pub around: Option<Arc<afresh::Around>>,
    /// Which of the four environments this is.
    ///
    /// Supplied rather than decided here. Telling Docker Engine from Docker
    /// Desktop means asking the daemon, and a core that guessed would be wrong
    /// silently — so the surface answers, and today it answers with what it can
    /// see until the engine adapter can tell it the rest.
    pub environment: Environment,
    /// Whether somebody asks for this now, or a surface or a job by itself.
    pub asker: Asker,
    /// Where this run keeps archives, and what writes them.
    ///
    /// Optional because where lemonfiber's own files live is the surface's answer
    /// and the surface can fail to give one: a machine that will not say where a
    /// configuration home is has no backups directory, and the commands that need
    /// one refuse rather than guessing at a path to write over.
    pub archives: Option<Archiving>,
    /// The key a catalogue index is verified against before a name is resolved
    /// through it, or nothing where this build carries none.
    ///
    /// The one this build was compiled with, and no surface offers a way to set it: a
    /// key an operator could replace would be a key anybody who can edit a file could.
    /// A field rather than a constant read in place, so a test can sign an index with a
    /// key it made.
    pub catalogue_key: Option<Box<crate::plugin::Key>>,
    /// The commit this build was made from, or nothing where it names none.
    ///
    /// The one this build was stamped with. A field rather than a constant read in
    /// place, so a test can be a build made from any commit, or from none.
    pub built_from: Option<&'static str>,
    /// What lives exactly as long as this context and its clones: the directories a
    /// test's context reads and writes, removed when the last clone drops.
    pub held: Arc<dyn std::any::Any + Send + Sync>,
    /// Who this run lets in through the web API, shared by every clone.
    pub admitting: Arc<super::admitting::Admitting>,
    /// What this run holds of its dashboard, shared by every clone.
    pub dashboarding: Arc<super::dashboarding::Dashboarding>,
    /// Where the fast panels of a gather are handed before its slow ones are in.
    pub early: Arc<dyn super::dashboarding::Early>,
    /// How this run serves the web surface, as it settled when it began, shared by every
    /// clone.
    pub served: Arc<crate::companion::served::Settled>,
    /// What this run serves the address the stack's services reach the core at with.
    pub listening: Arc<dyn crate::listener::Listens>,
    /// What the act this run carries out has that address served with, shared by every clone.
    pub act: Arc<crate::listener::Act>,
    /// The name an accepting reply gave the work this run does, where one did.
    pub job: Option<String>,
    /// The images the act this run carries out waits for no more, shared by every clone.
    pub given_up: Arc<super::engine::registry::GivenUp>,
}

/// A validator proving credentials against the real services, over `http` and over
/// a real NNTP dialer — and only where this machine's settings allow the request.
///
/// Both transports, because setup proves a Usenet login as well as an indexer key,
/// and a validator with no transport for one reports it unreachable rather than
/// pretending it was proven. Wrapped in what the operator permits, so a credential
/// whose proof would leave this machine against their settings is recorded unproven
/// instead of being proven anyway.
fn live(http: &Arc<dyn Http>, nntp: Arc<dyn Nntp>, reaching: Reaching) -> Arc<dyn Validator> {
    Arc::new(crate::validate::Allowed::new(
        Arc::new(Live::with_nntp(Arc::clone(http), nntp)),
        reaching,
    ))
}

impl Ctx {
    /// The filesystem as something that can only be asked what it *is*.
    ///
    /// The same object, held as the narrower trait. A caller that needs to know whether
    /// a path can hold a hardlink gets exactly that and no way to write, remove, or link
    /// anything — which is what lets a migration survey report what somebody's layout
    /// costs without being able to rearrange it.
    #[must_use]
    pub fn storage(&self) -> Arc<dyn Storage> {
        Arc::clone(&self.seams.filesystem) as Arc<dyn Storage>
    }

    /// A context over the seams a surface handed it, against a given stack.
    #[must_use]
    pub fn new(seams: Seams, stack: Source, settings: Settings, environment: Environment) -> Self {
        // Built here rather than handed over, because it is written over the runner
        // rather than over the machine: asking this machine its name means running a
        // program, and which program runner that is, is this context's answer already.
        let site: Arc<dyn Site> = Arc::new(crate::network::Here::over(Arc::clone(&seams.runner)));
        // One object answering every question about this machine's state, held as the
        // seams that ask them, for the reason the site is built here.
        let asking = Arc::new(crate::machine::Asking::over(Arc::clone(&seams.runner)));
        let started: Arc<dyn Started> = Arc::clone(&asking) as Arc<dyn Started>;
        let power: Arc<dyn Supply> = Arc::clone(&asking) as Arc<dyn Supply>;
        let running: Arc<dyn Running> = asking as Arc<dyn Running>;
        Self {
            dry_run: false,
            force: false,
            coming: Arc::default(),
            parted: false,
            validator: live(
                &seams.http,
                Arc::clone(&seams.nntp),
                settings.reaching.clone(),
            ),
            seams,
            site,
            started,
            power,
            running,
            // Nobody, until a surface says otherwise. A context is built before the
            // thing that would listen exists in both surfaces, and a default that
            // said something would have to guess where.
            narrator: Arc::new(Silent),
            said: Arc::default(),
            // Nobody either, and for the same reason.
            steps: Arc::new(Unheard),
            // Nobody to ask, until a surface with a person at a keyboard says so.
            asking: Arc::new(Nobody),
            patience: PATIENCE,
            stack,
            settings,
            around: None,
            asker: Asker::Somebody,
            environment,
            // Nowhere, until a surface says where. Resolving the configuration
            // home means asking the operating system, which is the surface's
            // half of this and not something a default could stand in for.
            archives: None,
            catalogue_key: crate::plugin::catalogue::carried().map(Box::new),
            built_from: crate::stack::BUILT_FROM,
            held: Arc::new(()),
            admitting: Arc::default(),
            dashboarding: Arc::default(),
            early: Arc::new(super::dashboarding::Unheard),
            served: Arc::default(),
            listening: Arc::new(crate::listener::Nowhere),
            act: Arc::default(),
            job: None,
            given_up: Arc::default(),
        }
    }

    /// The same context, keeping its archives where this says.
    ///
    /// How a surface hands over the two things a capture or a restore needs and no
    /// other command does: the layout to write into, and the adapter that turns
    /// trees into a `.tar.gz`. Given here rather than at [`Self::new`] because the
    /// packing lives in the binary, and a core that took it as a required argument
    /// would be a core every test had to hand an archiver it never uses.
    #[must_use]
    pub fn with_archives(mut self, archives: Archiving) -> Self {
        self.archives = Some(archives);
        self
    }

    /// The same context, listing images through the given seam.
    ///
    /// Lets what an uninstall would take be driven against an engine a test wrote
    /// down, so an image another project is standing on is exercised with one
    /// daemon and no second project.
    #[must_use]
    pub fn with_images(mut self, images: Arc<dyn Images>) -> Self {
        self.seams.images = images;
        self
    }

    /// The same context, asking the given seam where a path is.
    ///
    /// Lets the pre-flight that refuses a machine without the stack's location be
    /// driven against answers a test wrote down, including the one where the check
    /// itself has stopped working — which no real daemon will produce on demand.
    #[must_use]
    pub fn with_locations(mut self, locations: Arc<dyn Locations>) -> Self {
        self.seams.locations = locations;
        self
    }

    /// The same context, removing through the given eraser.
    ///
    /// The one seam a test cannot let out into a real filesystem and still be a
    /// test: what it removes does not come back.
    #[must_use]
    pub fn with_eraser(mut self, eraser: Arc<dyn Eraser>) -> Self {
        self.seams.eraser = eraser;
        self
    }

    /// The same context, reaching services over the given transport.
    ///
    /// The seam seeding is driven through in a test: a fake here answers as a
    /// service would, so wiring is exercised with nothing running.
    ///
    /// Proving a credential goes over the same transport, so this replaces the
    /// validator too — a context told to reach services through a fake and still
    /// proving keys against the real internet would be reaching the network from a
    /// test that said it was not. A caller that wants to script the outcomes
    /// themselves says so with [`Self::with_validator`], afterwards.
    #[must_use]
    pub fn with_http(mut self, http: Arc<dyn Http>) -> Self {
        self.validator = live(
            &http,
            Arc::clone(&self.seams.nntp),
            self.settings.reaching.clone(),
        );
        self.seams.http = http;
        self
    }

    /// The same context, proving credentials through the given validator.
    ///
    /// For a caller that wants the outcome itself rather than the service that
    /// produces one: a test naming what a rejected key comes to says so here
    /// instead of scripting the answer an indexer would have given.
    #[must_use]
    pub fn with_validator(mut self, validator: Arc<dyn Validator>) -> Self {
        self.validator = validator;
        self
    }

    /// The same context, writing down what leaves this machine.
    ///
    /// Given a path rather than finding one: where this machine keeps its files is
    /// the edge's question, and a core that answered it would be a core that knows
    /// what an operating system is.
    ///
    /// Wrapped **outside** whatever is already there, so what is written down is
    /// what actually left rather than what a caller asked for — three attempts at
    /// one request are three things that went, and an operator checking what was
    /// sent is owed all three.
    ///
    /// The engine is wrapped into the same record, because the address the tunnel
    /// leaves by is fetched from inside a container rather than sent from here, and
    /// that fetch is the request that most often leaves the house.
    #[must_use]
    pub fn recording_at(mut self, at: std::path::PathBuf) -> Self {
        let ledger = Arc::new(crate::recording::Ledger::at(at));
        let http: Arc<dyn Http> = Arc::new(crate::recording::Recording::sharing(
            Arc::clone(&self.seams.http),
            Some(Arc::clone(&ledger)),
            Arc::clone(&self.seams.clock),
        ));
        self.seams.engine = Arc::new(crate::recording::Inside::around(
            Arc::clone(&self.seams.engine),
            ledger,
            Arc::clone(&self.seams.clock),
        ));
        self.with_http(http)
    }

    /// The same context, taking its randomness from the given seam.
    #[must_use]
    pub fn with_random(mut self, random: Arc<dyn Random>) -> Self {
        self.seams.random = random;
        self
    }

    /// The same context, asking the given seam which addresses a name stands for.
    #[must_use]
    pub fn with_resolver(mut self, resolver: Arc<dyn crate::ports::Resolver>) -> Self {
        self.seams.resolver = resolver;
        self
    }

    /// The same context, asking the given seam what a container registry publishes.
    #[must_use]
    pub fn with_registry(mut self, registry: Arc<dyn crate::ports::registry::Registry>) -> Self {
        self.seams.registry = registry;
        self
    }

    /// The same context, running an image's own program through the given seam.
    #[must_use]
    pub fn with_program(mut self, program: Arc<dyn crate::ports::program::Program>) -> Self {
        self.seams.program = program;
        self
    }

    /// The same context, asking the given seam where this machine is.
    ///
    /// Lets the address a household is handed be asserted, which the real one
    /// cannot be: what this machine is called and which address it answers on are
    /// different on every machine that runs the tests.
    #[must_use]
    pub fn with_site(mut self, site: Arc<dyn Site>) -> Self {
        self.site = site;
        self
    }

    /// The same context, reaching the filesystem through the given seam.
    ///
    /// Lets seeding's key-reading be driven from a fake that hands back a
    /// configuration without a service ever having written one.
    #[must_use]
    pub fn with_filesystem(mut self, filesystem: Arc<dyn FileSystem>) -> Self {
        self.seams.filesystem = filesystem;
        self
    }

    /// The same context, saying what it waits for through the given narrator.
    ///
    /// How a surface hears a wait: the command line puts the words under the command
    /// it is running, and the web surface says them on the stream a browser already
    /// holds open. Neither reaches into the wait, and the wait knows about neither.
    #[must_use]
    pub fn with_narrator(mut self, narrator: Arc<dyn Narrator>) -> Self {
        self.narrator = narrator;
        self.said = Arc::default();
        self
    }

    /// The same context, asked by a surface by itself rather than by somebody now.
    #[must_use]
    pub const fn by_itself(mut self) -> Self {
        self.asker = Asker::Itself;
        self
    }

    /// Say `what` through the narrator, where this run has not said it before.
    pub(crate) async fn said_once(&self, what: &str) {
        let is_new = self
            .said
            .lock()
            .is_ok_and(|mut said| said.insert(what.to_owned()));
        if is_new {
            self.narrator.say(what).await;
        }
    }

    /// The same context, walking trees through the given seam.
    ///
    /// Lets a reckoning be driven over a tree a test described, so what a full disk
    /// comes to is exercised without one.
    #[must_use]
    pub fn with_occupancy(mut self, occupancy: Arc<dyn Occupancy>) -> Self {
        self.seams.occupancy = occupancy;
        self
    }

    /// The same context, asking the given seam whether a path is still there.
    ///
    /// Lets a guard be driven against a drive a test scripted, with nothing unplugged.
    #[must_use]
    pub fn with_volume(mut self, volume: Arc<dyn Volume>) -> Self {
        self.seams.volume = volume;
        self
    }

    /// The same context, handing long-running commands to the given manager.
    ///
    /// The default is the one that configures nothing, because which manager this
    /// machine has is resolved where the platform is read and handed in — leaving
    /// a context nobody told answering honestly that it hosts nothing rather than
    /// guessing at a manager.
    #[must_use]
    pub fn with_hosting(mut self, hosting: Arc<dyn Host>) -> Self {
        self.seams.hosting = hosting;
        self
    }

    /// The same context, finding the household through `household` when somebody is
    /// checked against it, with a register of its own.
    #[must_use]
    pub fn with_household(mut self, household: Arc<dyn super::admitting::AtHand>) -> Self {
        self.admitting = Arc::new(super::admitting::Admitting::over(household));
        self
    }

    /// The same context, saying what a walk has done through the given narrator.
    ///
    /// How a surface watches a walk: the command line puts each step under the
    /// command it is running, and the web surface says it on the stream a browser
    /// already holds open.
    #[must_use]
    pub fn with_steps(mut self, steps: Arc<dyn Stepwise>) -> Self {
        self.steps = steps;
        self
    }

    /// The same context, asking the operator for a value through this.
    #[must_use]
    pub fn with_asking(mut self, asking: Arc<dyn Asking>) -> Self {
        self.asking = asking;
        self
    }

    /// The same context, willing to wait a different length of time.
    #[must_use]
    pub const fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// The same context, handing the first wave of a gather to `early`.
    #[must_use]
    pub fn with_early(mut self, early: Arc<dyn super::dashboarding::Early>) -> Self {
        self.early = early;
        self
    }

    /// The same context, in rehearsal.
    #[must_use]
    pub fn rehearsing(mut self) -> Self {
        self.dry_run = true;
        self
    }

    /// The same context, taking the stack from whatever claimed it.
    ///
    /// A per-run decision rather than a setting, and carried here for the same reason
    /// a rehearsal is: it is true of everything this invocation does, and threading it
    /// through every call that might eventually reach a lock would put it in signatures
    /// that have nothing to do with it.
    #[must_use]
    pub fn forcing(mut self) -> Self {
        self.force = true;
        self
    }
}

/// How long starting waits for every service to settle.
///
/// Long enough for the slowest first run on a spinning disk, and bounded
/// because a wait with no end is indistinguishable from a hang.
///
/// Reachable because two other places state this length rather than choose it:
/// the sample the contract publishes, and the test that reads back the sentences
/// a wait produces. Both were a hand-copied `180` and would have gone on passing
/// after this was tuned, saying a length no run was held to.
pub const PATIENCE: Duration = crate::patience::STARTING.longest();
