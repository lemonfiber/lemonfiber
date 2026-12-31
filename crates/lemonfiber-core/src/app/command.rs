//! What a surface is asking for, as a value.
//!
//! Apart from the dispatcher that routes it because the two are read for different
//! reasons: this is the whole of what any surface may ask, and a reader checking
//! that a command line, a browser and a screen offer the same things reads it
//! without the routing in the way. The dispatcher lives beside it and matches on
//! every variant here, so nothing can be added without somewhere to send it.

use super::{authoring, plugins, repair, setup::SetupAction, update, Waiting};

mod alerts;
mod allowance;
mod bandwidth;
mod credentials;
mod diagnosing;
mod doorway;
mod downloading;
mod exporting;
mod fetching;
mod filling;
mod gathering;
mod halting;
mod hosting;
mod household;
mod inviting;
mod letting_go;
mod migrate;
pub(crate) mod polling;
mod quality;
mod queueing;
mod reading_logs;
mod reclaiming;
mod restarting;
mod restoring;
mod setting;
mod settling;
mod surfacing;
mod teardown;
mod tracing;
mod uninstall;
mod viewing;
mod wishing;

pub use self::{
    alerts::AlertAction, allowance::Allowance, bandwidth::BandwidthAsked, credentials::Asking,
    diagnosing::Diagnosing, doorway::Doorway, downloading::Downloading, exporting::Exporting,
    exporting::Selecting, fetching::Fetching, gathering::Gathering, halting::Halting,
    letting_go::LettingGo, migrate::MigrateAction, quality::QualityAction,
    quality::SubtitlesAction, queueing::Queueing, reading_logs::ReadingLogs,
    reclaiming::Reclaiming, restarting::Restarting, restoring::Restoring, setting::Setting,
    settling::Entered, settling::Settling, teardown::Teardown, tracing::Tracing,
    uninstall::Removing, wishing::Wishing,
};
pub use filling::{Filling, Linking};
pub use hosting::{Hostable, Keeping, HOSTABLE};
pub use household::{Answer, Arranged, Chosen, Decision, Shelf, Whom};
pub use inviting::{AskedWhere, Inviting, Reissuing};
pub use polling::Polled;
pub use surfacing::Surfacing;
pub use viewing::{Live, PlayFrom, Shown, Viewing};

/// What a surface is asking for.
///
/// Deliberately exhaustive. The surfaces ship in the same binary, so a new
/// command should stop the build until every surface has decided what to do
/// with it — silently rendering nothing is the failure this prevents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Report the binary's version, and the engine's where it can be reached.
    Version,
    /// List the forms this stack declares.
    Forms,
    /// Say what naming these forms would come to, without running anything.
    Preview {
        /// The forms to resolve, as they were named.
        forms: Vec<String>,
    },
    /// Start one or more forms.
    Up {
        /// The forms to start, resolved to the union of their closures.
        forms: Vec<String>,
        /// The yes to installing the parts this build carries that the forms hold and this
        /// machine has never run: the offer a rehearsal named, and every approval their
        /// readings list, given apart from it.
        offer: Option<crate::app::engine::InstallsAgreed>,
    },
    /// Bring back what this machine was running, because it has just restarted.
    ///
    /// Apart from [`Command::Up`] because almost nothing about it is the same request: which forms
    /// it starts is the record's answer rather than the caller's, it declines where the operator
    /// stopped the stack on purpose or the machine is on its battery, it waits for an engine that
    /// is still starting, and it reports what it found to a condition store rather than to somebody
    /// watching. What it shares with `Up` is the start in the middle, which it runs by calling it.
    AtBoot,
    /// Run a run-and-exit service where one of its times fell due since the last minute a
    /// run accounted for, or a run is owed; what the host's scheduler calls every minute.
    Run {
        /// The service.
        service: String,
        /// Whether it runs at once, whether or not one of its times fell due.
        now: bool,
    },
    /// Start named services, leaving the rest of the form where it is.
    ///
    /// Apart from [`Command::Up`] for the reason [`Command::Halt`] is apart from
    /// [`Command::Down`]: bringing a form up creates everything its closure holds,
    /// and this starts the ones named. Compose spells them differently too.
    Start {
        /// The forms the services belong to; none means the whole stack.
        forms: Vec<String>,
        /// The services to start.
        services: Vec<String>,
    },
    /// Stop and remove what a form started.
    Down(Teardown),
    /// Stop named services, leaving the rest of what is running alone.
    ///
    /// Apart from [`Command::Down`] because they are different requests, not one
    /// request with an argument: a teardown removes what a form started, and this
    /// stops services that stay where they are. Compose spells them differently too.
    Halt(Halting),
    /// Make these forms the active set, stopping only what falls outside them.
    Switch {
        /// The forms to switch to, resolved to the union of their closures.
        forms: Vec<String>,
        /// The yes to installing the parts this build carries that the forms hold and this
        /// machine has never run: the offer a rehearsal named, and every approval their
        /// readings list, given apart from it.
        offer: Option<crate::app::engine::InstallsAgreed>,
    },
    /// Restart services without touching the rest.
    Restart(Restarting),
    /// Fetch newer images without applying them.
    Pull {
        /// The forms whose images to fetch.
        forms: Vec<String>,
    },
    /// Read one setting.
    ConfigGet {
        /// The setting to read.
        key: String,
    },
    /// Change one setting.
    ///
    /// Read twice where the change costs something. Unconfirmed it shows the
    /// difference between what the setting holds and what it would hold, says what
    /// changing it affects, and writes nothing; confirmed it applies what was read.
    ConfigSet(Setting),
    /// Show every setting, with credentials withheld.
    ConfigShow,
    /// Report what each service is actually doing.
    Status {
        /// The forms to report on; empty reports on the whole stack.
        forms: Vec<String>,
    },
    /// Run the diagnostic checks: the whole suite, one category, or one check.
    Doctor(Diagnosing),
    /// Offer what the diagnosis found that lemonfiber can put right, and carry out
    /// whatever this run was given consent for.
    ///
    /// Apart from [`Command::Doctor`] because looking and changing are two errands:
    /// a diagnosis is a read every surface serves without asking anybody anything,
    /// and this states what each repair would do and what else changes if it does,
    /// and then acts only on what was agreed to.
    Repair {
        /// How much of the putting-right this run was given consent for.
        consent: repair::Consent,
        /// Whether the checks that disturb the running system are included, which
        /// is a decision apart from consenting to any repair they turn up.
        disruptive: bool,
    },
    /// Put back what one run of changes did.
    ///
    /// Its own command rather than an argument to [`Command::Repair`]: what reversing a
    /// run takes and which of its changes need a service to reach are the core's to
    /// decide, so the surface carries only which run.
    ///
    /// `None` is the last repair and nothing else, which is what `doctor --undo` asks
    /// and what this command meant before a run could be named. `Some` is the stamp an
    /// entry in the history carries, and names the whole run that entry belongs to — the
    /// unit an operator agreed to, never half of one.
    Undo {
        /// When the run to put back was made, or `None` for the last repair.
        run: Option<crate::instant::Instant>,
        /// What was said to the files it deletes, where it deletes any.
        agreed: crate::app::putting_back::Agreed,
    },
    /// Show or change the quality preset — how good media should look, and how
    /// much disk it should cost — in plain language.
    Quality(QualityAction),
    /// Show the subtitle finder, fetch subtitles now, or prove its wiring.
    Subtitles(SubtitlesAction),
    /// Show or change what the operator is told about, which setup asks for once
    /// and nothing else could revise.
    Alerts(AlertAction),
    /// Show everything lemonfiber changed, and how far each could be put back.
    History,
    /// Report what is already on this machine, so an operator with a setup of their
    /// own can see what lemonfiber found before deciding anything.
    Migrate(MigrateAction),
    /// Upgrade existing content to the chosen preset — a separate, explicit action
    /// whose bandwidth cost is stated, and which does nothing until confirmed. Its
    /// own command rather than a quality action because it reaches the services
    /// asynchronously, where the others only read and write the recorded choice.
    QualityUpgrade {
        /// Whether the operator confirmed the cost; without it, only the cost is
        /// stated and nothing is triggered.
        confirm: bool,
    },
    /// Choose the audio format for music — media with no resolution — and apply it to
    /// the music service. Its own command, like the upgrade, because it reaches the
    /// service asynchronously rather than only recording a choice.
    QualityMusic {
        /// The audio format to record and apply.
        format: crate::audio::Format,
        /// How far the operator has said yes: unsaid, the choice is only reviewed.
        yes: crate::reconfigure::Yes,
    },
    /// Follow one item across the services and report where it is — "where is my
    /// show?" — searched for by a human term rather than an internal id.
    Trace(Tracing),
    /// Report what one member can watch, as the media server answers it for them.
    ///
    /// Apart from [`Command::Household`] because they are different questions: that one
    /// is what the household has *asked for*, and this is what is already here. One
    /// member rather than all of them, because the shelf is different for every account
    /// and a single answer would be wrong for whoever it was not read as.
    Held(Shelf),
    /// One title, what a member was part-way through, a grant for a device to play on,
    /// or how far a member got.
    Viewing(Viewing),
    /// A member's search for titles beyond the house, or their ask for one.
    Wish(Wishing),
    /// Report what the media server is playing now: who is watching what, and where.
    ///
    /// Every session in the house, or one member's. A member asking is answered with
    /// their own and nobody else's, because the command they reach names them.
    Playing {
        /// The member to narrow to, by name or by the id the server files them under,
        /// or every session where absent.
        member: Option<String>,
    },
    /// Report what the household has asked for and where each request stands, in the
    /// words the member who asked would use rather than the services' own.
    Household {
        /// The member to narrow to, or every member where absent. Narrowed to the
        /// household's defaults, it is what somebody invited with them would be told.
        member: Option<Whom>,
    },
    /// Choose what the household may ask for — the policy, the limit, or both, for
    /// everybody or for one person.
    ///
    /// Answers with the household as it now stands rather than with a report of its
    /// own, the way a forget answers with what is left: what an operator wants to see
    /// after changing a limit is the limit, on the people it applies to.
    Allowing(Chosen),
    /// Rule on one request that is waiting, letting it through or turning it down.
    ///
    /// Apart from [`Command::Allowing`] because they are different errands: one settles
    /// what a household may ask for from now on, and this settles one thing somebody
    /// already asked for. Answers with the household for the same reason that one does.
    Deciding(Decision),
    /// Close the requests nobody has ruled on, once they have waited as long as the
    /// household agreed to let them.
    ///
    /// **The second command with no ending of its own, and the only one that acts while
    /// nobody is watching.** So what makes it something other than a policy nobody
    /// consented to is that the period is named rather than defaulted, that it is written
    /// down where the household reading and the message a member is handed both say it in
    /// advance, and that this stops the moment the arrangement it began under stops being
    /// the arrangement in force.
    ///
    /// Nothing starts it. Answers with the household for the same reason the two above
    /// do — what an operator wants to see after something was closed is who is now
    /// waiting on them and what became of the words.
    Expiring(Arranged),
    /// List the items whose downloads are stuck, each named so it links to its own
    /// trace — the landing point for "N items stuck".
    Stuck,
    /// List the automations this stack runs, show, run or prove one, or a member's own history.
    Automations(crate::automations::Automating),
    /// Say when this machine last started, what the post-boot verification after it came
    /// to, and since when the stack has failed to come back.
    Boot,
    /// Say what the outside watcher sees beside what each of its monitors covers, whether
    /// it answers at all, and what no active monitor covers.
    Watcher,
    /// Say what backup or restore is running on this machine now, how far it has got, and
    /// whether it is working, held to the operator's limit, or stalled.
    Copying,
    /// Say what the download queue holds that is wedged, why, and what the newest runs
    /// did to it; or run one pass now.
    Queue(Queueing),
    /// Name the one address to hand somebody who lives here, and say where it stands —
    /// including that there is none, where this stack runs nothing they could begin at.
    FrontDoor(Doorway),
    /// Say how the stack runs without lemonfiber, and the plain Compose words that start it.
    Stack,
    /// Say what setup settled, read from the configuration as it stands, and whether this
    /// stack is set up.
    Settled,
    /// List the releases in this build's record, what the household has asked for, and
    /// the checks found wrong, each newest first, for a surface to mark what is new.
    News,
    /// Pair a phone with this stack, or replace the certificate a paired phone pins.
    Companion(crate::companion::Asked),
    /// Say what one of this product's words means, at length.
    ///
    /// Answered from a table compiled into the binary, so it needs neither a stack nor a daemon.
    Explain {
        /// The word, as it would be said.
        word: String,
    },
    /// List every word this product explains.
    ///
    /// Apart from [`Command::Explain`] the way listing forms is apart from
    /// resolving them: a surface that has to name a word cannot know the names in
    /// advance, and asking is what keeps it from carrying its own copy of the table.
    Glossary,
    /// Say which app to use on which device, and where the honest answer is to use something else.
    ///
    /// A read with no arguments. The table it answers with is the same for every
    /// machine — the client landscape belongs to the platforms rather than to this
    /// stack — and nothing is asked of the engine to build it.
    Clients,
    /// Offer somebody in the house an account on the media server, holding a password nobody
    /// is told until they choose their own. Takes back any nobody took up in time on the way
    /// past, since nothing runs between commands to.
    Invite(Inviting),
    /// Give somebody a new way in to the account they have, ending every other.
    ///
    /// The operator never chooses or reads a password: what is handed back is the
    /// invitation to send them, with a link where they choose their own. Another
    /// administrator's is the exception, shown once at the command line.
    Reissue(Reissuing),
    /// Hand somebody's device the way onto the stack, and say whether it arrived. Makes
    /// no account: a name with none behind it is answered as not provisioned.
    Handoff {
        /// Whose device is being handed over.
        name: String,
    },
    /// Take somebody out of the household, revoking their access to both the media
    /// server and the request service.
    ///
    /// Because it throws away what cannot be got back — their watch history goes with
    /// the account, and the request service destroys what they asked for — it says
    /// what would go, and does nothing until its offer is answered.
    Remove {
        /// Whose account to take away.
        name: String,
        /// The offer being answered, as the reading that made it printed it.
        agreement: Option<String>,
    },
    /// Say what each service in this stack is for, what going without it costs, how
    /// much that matters, and what became of anything the stack has dropped.
    ///
    /// A read with no arguments, over the manifest and nothing else. What a service is
    /// for is a property of the stack rather than of the caller, so there is nothing to
    /// narrow it by — and an operator who cannot tell which of nineteen names matters
    /// is asking about all of them rather than about the one they can already name.
    Catalogue,
    /// Say what this stack wires to what, and how each link was settled.
    Wiring(Linking),
    /// Read every setting and secret the services read, or change one setting.
    Settings(Settling),
    /// List everything that leaves this machine: what lemonfiber asks of the world
    /// on its own account, and what the stack's own services ask of it.
    ///
    /// A read with no arguments. What it answers depends on this machine's settings
    /// and on the stack the manifest declares, so there is nothing for a caller to
    /// narrow it by — and an enumeration a surface could narrow would be one an
    /// operator could be shown half of.
    Outbound,
    /// Say where every service in this stack comes from: its licence, the project
    /// that publishes it, and the exact version this stack pins.
    ///
    /// A read with no arguments, over the manifest and nothing else. What it answers
    /// is what the stack declares about itself, so there is nothing for a caller to
    /// narrow it by — and an operator checking whether everything they run is open
    /// source is asking about all of it rather than about one service.
    Provenance,
    /// Say which credentials this stack holds, or act on one of them.
    ///
    /// One inventory over every secret in the stack, whoever produced it: what each is,
    /// what authenticates with it, where the value lives and where it stands — and never
    /// the value itself. The two things that can be asked of a line of it travel under
    /// the same word, because an operator reading that a credential has gone stale is
    /// one keystroke from wanting to replace it.
    Credentials(Asking),
    /// List what lemonfiber keeps on this machine: what each thing is, where it is,
    /// and why it is kept.
    ///
    /// A read with no arguments. What it answers is the layout this build carries
    /// against the directories this machine resolved, and there is nothing to narrow
    /// it by — a disclosure a surface could ask for half of is one an operator could
    /// be shown half of.
    Stored,
    /// Install a plugin, or say what is installed already.
    Plugins(plugins::Asked),
    /// Say what the plugin catalogue offers to install, from its verified index.
    PluginCatalogue,
    /// Read a plugin's own source as its author would, with no stack.
    Authoring(authoring::Asked),
    /// Set the web interface's password the operator types twice, revoking every device
    /// key registered under the one before.
    Password,
    /// Remove everything lemonfiber keeps on this machine.
    ///
    /// The whole of it: every location the layout names sits under one of two
    /// directories, and both go. What is not lemonfiber's — the library, the
    /// containers — is named in the answer and never touched.
    Forget {
        /// Whether the operator confirmed the loss; without it, what would go is listed.
        confirm: bool,
        /// The name of the listing agreed to though Docker does not say whether a service runs.
        unseen: Option<String>,
    },
    /// Say where this copy of lemonfiber stands, and what moving it would come to.
    ///
    /// A read, and it replaces nothing: what it answers with is the exact command for
    /// whichever tool owns the copy that is running. Naming a version asks about that
    /// one instead of the newest, which is how going back is asked for.
    SelfUpdate {
        /// The version to move to, where the operator named one rather than asking
        /// about whatever is newest.
        to: Option<String>,
    },
    /// Take lemonfiber off this machine, at one of four removals.
    ///
    /// One value rather than a table of fields, because a removal is one decision
    /// with parts. Unconfirmed it enumerates what would go — every container, image
    /// and path, with what each occupies — and takes nothing. Confirmed it removes
    /// exactly that, and the one tier that reaches the operator's own content takes
    /// nothing without an agreement naming the reading it was given for.
    Uninstall(Removing),
    /// Account for the disk: where the room went, when it runs out, and what could
    /// be got back.
    ///
    /// The shape a stop-seeding takes: unanswered it reports and offers, naming the offer;
    /// answered with that name it takes what the report named as costing nothing, or the
    /// categories of it `only` names. Nothing else can be chosen: a seeding torrent's
    /// removal has a consequence outside this machine and is named and left, and something
    /// the operator asked to be left alone is not on offer at any level of fullness.
    Space(Reclaiming),
    /// Ask the download client to let one completed download go, files and all.
    StopSeeding(LettingGo),
    /// Account for the line: what it carries, what the stack may take of it, and
    /// whether the clients are keeping to that.
    ///
    /// The same two halves the disk accounting has. Asked nothing it reads and
    /// reports; asked for a limit it declares one and hands it to every download
    /// client, then reads back what each says — because a client that accepts a
    /// setting and does not apply it looks exactly like one that did.
    Bandwidth(BandwidthAsked),
    /// Pause every download client the stack runs, or let them all fetch again.
    Downloads(Downloading),
    /// Mint, list or revoke the keys another program reaches the web surface with.
    Keys(crate::keys::run::Asked),
    /// Register, list or revoke the keys a phone proves the operator with.
    DeviceKeys(crate::device_keys::run::Asked),
    /// Register, list or remove the phones that asked to be woken.
    PushEndpoints(crate::push::run::Asked),
    /// What was asked of the back-ends alerts are delivered to.
    Notify(crate::notify::configuring::Asked),
    /// Guard the data location while the given forms run, stopping them the moment
    /// it disappears: it holds until the location is lost or nobody asks any more.
    Watch {
        /// The forms to stop if the data location is lost.
        forms: Vec<String>,
    },
    /// Learn what the line carries and look for a newer lemonfiber, every hour, for
    /// as long as it is left running.
    Upkeep,
    /// Say what this machine keeps running for lemonfiber, or change it.
    Hosting(Keeping),
    /// Add one thing end to end, saying each step as it happens.
    ///
    /// Naming nothing asks for something safe to be suggested, because a first
    /// attempt that fails on an obscure choice teaches the wrong lesson entirely.
    Walkthrough {
        /// What to add, as it would be said, or nothing to be suggested something.
        item: Option<String>,
    },
    /// Whether a walkthrough is worth offering this stack, and which one.
    WalkthroughOffer,
    /// What the web surface asks of the core for itself, settling nothing first.
    Surface(Surfacing),
    /// Who comes in through the web API: a sign-in, or who the session or key a request
    /// carried proves it to be.
    Admission(super::admitting::Asked),
    /// Read what the services wrote to their logs, each line said through the narrator
    /// as it arrives.
    Logs(ReadingLogs),
    /// Settle how the web surface is served: the certificate it presents, the name it
    /// answers to, and the record pairing reads back.
    Served(crate::companion::served::Served),
    /// Say what is still coming down inside what a stop would stop, which it would interrupt.
    InFlight {
        /// The forms a stop would stop, or none for the whole stack.
        forms: Vec<String>,
        /// The services of those forms a stop would stop, or none for all of them.
        services: Vec<String>,
    },
    /// Say how this run serves the web surface, as [`Command::Served`] settled it when the
    /// run began, making, replacing and writing nothing.
    Serving,
    /// Wire the stack's services to each other, idempotently.
    Seed,
    /// Adopt the operator's current edits as lemonfiber's expected state, so they
    /// stop reporting as drift and are kept across future seeds and restores. Wires
    /// what is missing as a seed does, and promotes every drifted value to adopted.
    Adopt,
    /// Put the stack back to lemonfiber's own state, reverting every operator edit — the
    /// opposite of adopt. Because it discards their work, it names what will be lost and
    /// does nothing until its offer is answered: until then it only previews the reverts.
    Reset {
        /// The offer being answered, as the reading that made it printed it.
        agreement: Option<String>,
    },
    /// Move the stack onto the image versions this build pins.
    ///
    /// Unconfirmed it says what would change and touches nothing; confirmed it takes
    /// those steps, one service at a time, behind a backup. The two are one command
    /// because they are one request read twice — what a browser agrees to is what it
    /// was shown.
    Update(update::Asked),
    /// Capture the configuration to a backup archive, so it stops being precious.
    Backup {
        /// The one service to capture instead of the whole stack, or every one of
        /// them where absent.
        service: Option<String>,
    },
    /// Gather everything somebody helping would ask for, with every value not named
    /// safe replaced by a stand-in.
    Support(Gathering),
    /// List the backup archives this machine has kept, by the names they were written under.
    ///
    /// The half of a restore that comes before naming one, apart from it the way
    /// listing forms is apart from resolving them: a surface that has to name an
    /// archive cannot know the names in advance, and the one with no filesystem in
    /// front of it cannot look.
    Archives,
    /// Put a configuration back from a backup archive.
    Restore(Restoring),
    /// Walk first-run setup: read where it stands, answer one question, move
    /// between them, or apply what has been answered.
    ///
    /// One step per command rather than the whole conversation, because a surface that cannot hold
    /// a conversation must still be able to have one — and the answers gathered so far live in the
    /// resumable progress file between them, which is where a terminal run keeps them too.
    Setup(SetupAction),
}
