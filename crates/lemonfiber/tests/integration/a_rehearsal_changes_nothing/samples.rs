//! A sample of every command, grouped by what it acts on.

use super::a_plugin_source;
use lemonfiber_core::app::Restarting;
use lemonfiber_core::app::{
    plugins, AlertAction, Arranged, Asking, BandwidthAsked, Chosen, Command, Decision, Diagnosing,
    Filling, Gathering, Inviting, Keeping, LettingGo, Linking, Live, MigrateAction, Owning,
    PlayFrom, QualityAction, Queueing, Reissuing, Removing, Restoring, Setting, Settling,
    SetupAction, Teardown, Tracing, Viewing, Waiting,
};
use lemonfiber_core::app::{
    AnnounceAction, Automating, CleanupAction, CrossSeedAction, MetricsAction, PlaybackStatsAction,
};
use lemonfiber_core::companion;
use lemonfiber_core::config::Protocols;
use lemonfiber_core::doctor::Narrowing;
use lemonfiber_core::instant::Instant;

/// The subcommands that never become a [`Command`], and why.
///
/// Named rather than filtered by shape, so that adding a fifth means saying what it
/// is. Following a log is a stream rather than an answer; the terminal is a program
/// that then issues commands of its own, each of which arrives here under its own
/// name; and the pass service answers the stream guard inside its own container for
/// as long as it runs, reading only the files it is mounted. `help` is clap's, not
/// lemonfiber's, and answers nothing.
///
/// `plugin` was on this list while every word under it was a generated document
/// answering the same on every machine. Two of them are not: one settles what
/// installing somebody else's plugin decides and writes it down, and the other reads
/// that back. So the word is dispatched now and is driven below, which is what makes
/// the sentence this list is for — *reading one asks nothing of this machine* — stop
/// covering a word that writes.
pub(super) const NOT_DISPATCHED: [&str; 4] = ["logs", "ui", "pass", "help"];

/// What a rehearsal of each subcommand is driven with.
///
/// One sample per subcommand, and a second for `plugin`, whose `record` refuses the
/// flag where its `install` rehearses. Each is the shape that changes the most: a
/// `config set` rather than a `config show`, a rotate rather than a read. A sample
/// that took the harmless branch would pass this while saying nothing about the one
/// that matters.
pub(super) fn samples() -> Vec<(&'static str, Command)> {
    let mut all = over_the_stack();
    all.extend(over_the_household());
    all.extend(over_what_a_member_watches());
    all.extend(over_what_this_machine_keeps());
    all.extend(over_where_alerts_go());
    all.extend(over_the_keys());
    all.extend(beside_the_stack());
    all
}

/// What runs beside the stack: the watcher outside it and each automation.
fn beside_the_stack() -> Vec<(&'static str, Command)> {
    vec![
        ("watcher", Command::Watcher),
        ("automations", Command::Automations(Automating::List)),
        (
            "cross-seed",
            Command::Automations(Automating::CrossSeed(CrossSeedAction::Search)),
        ),
        (
            "announce",
            Command::Automations(Automating::Announce(AnnounceAction::Reload)),
        ),
        (
            "playback-stats",
            Command::Automations(Automating::PlaybackStats(PlaybackStatsAction::Backfill)),
        ),
        (
            "cleanup",
            Command::Automations(Automating::Cleanup(CleanupAction::Plan)),
        ),
        (
            "metrics",
            Command::Automations(Automating::Metrics(MetricsAction::Scrape)),
        ),
    ]
}

/// The keys programs hold, and the authenticator metadata a browser's device key is read
/// against.
fn over_the_keys() -> Vec<(&'static str, Command)> {
    vec![
        // The revoke rather than the mint, which is refused under the flag: a rehearsed
        // revoke that leaked through would cut a program off its stack.
        (
            "key",
            Command::Keys(lemonfiber_core::keys::run::Asked::Revoke {
                name: "home-assistant".to_owned(),
                by: lemonfiber_core::keys::Minter::Operator,
            }),
        ),
        (
            "device-key",
            Command::DeviceKeys(lemonfiber_core::device_keys::run::Asked::Import {
                metadata: "a.metadata.file".to_owned(),
                password: false,
                from: None,
            }),
        ),
    ]
}

/// What a member watches: the live TV channels and guide, a channel tuned, and a title
/// played.
fn over_what_a_member_watches() -> Vec<(&'static str, Command)> {
    vec![
        (
            "channels",
            Command::Viewing(Viewing::Channels {
                member: "anybody".to_owned(),
            }),
        ),
        (
            "guide",
            Command::Viewing(Viewing::Guide {
                member: "anybody".to_owned(),
            }),
        ),
        (
            "tune",
            Command::Viewing(Viewing::Tune {
                member: "anybody".to_owned(),
                live: Live::Open("a-channel".to_owned()),
            }),
        ),
        (
            "play",
            Command::Viewing(Viewing::Play {
                member: "anybody".to_owned(),
                id: "0123456789abcdef0123456789abcdef".to_owned(),
                from: PlayFrom::Device("a-phone-0123".to_owned()),
            }),
        ),
    ]
}

/// The phones that asked to be woken and the back-ends alerts are delivered to.
fn over_where_alerts_go() -> Vec<(&'static str, Command)> {
    vec![
        (
            "push-endpoint",
            Command::PushEndpoints(lemonfiber_core::push::run::Asked::Remove {
                name: "pixel".to_owned(),
                owner: None,
            }),
        ),
        (
            "notify",
            Command::Notify(lemonfiber_core::notify::configuring::Asked::Remove {
                id: "home-ntfy".to_owned(),
            }),
        ),
    ]
}

/// The stack itself, and the settings that describe it.
fn over_the_stack() -> Vec<(&'static str, Command)> {
    vec![
        ("version", Command::Version),
        ("forms", Command::Forms),
        (
            "migrate",
            Command::Migrate(MigrateAction::Act {
                mode: lemonfiber_core::migration::mode::Mode::Adopt,
                confirmed: true,
            }),
        ),
        (
            "up",
            Command::Up {
                forms: Vec::new(),
                offer: None,
            },
        ),
        (
            "down",
            Command::Down(Teardown {
                forms: Vec::new(),
                wait: Waiting::ForTheDownloads,
            }),
        ),
        (
            "switch",
            Command::Switch {
                forms: vec!["library".to_owned()],
                offer: None,
            },
        ),
        (
            "restart",
            Command::Restart(Restarting {
                forms: Vec::new(),
                services: Vec::new(),
                offer: None,
            }),
        ),
        (
            "run",
            Command::Run {
                service: "configarr".to_owned(),
                now: true,
            },
        ),
        ("pull", Command::Pull { forms: Vec::new() }),
        ("ps", Command::Status { forms: Vec::new() }),
        (
            "config",
            Command::ConfigSet(Setting::to("DATA_ROOT", "/srv/library").agreed(true)),
        ),
        (
            "alerts",
            Command::Alerts(AlertAction::Set(
                lemonfiber_core::alert::Appetite::Everything,
            )),
        ),
        (
            "quality",
            Command::Quality(QualityAction::Set {
                preset: lemonfiber_core::quality::Preset::Maximum,
                media_type: None,
                confirm: true,
            }),
        ),
        (
            "subtitles",
            Command::Subtitles(lemonfiber_core::app::SubtitlesAction::Prove),
        ),
        (
            "doctor",
            Command::Doctor(Diagnosing {
                narrowing: Narrowing::Suite,
                disruptive: false,
                by_hand: false,
                accept: Some("storage.one-filesystem".to_owned()),
            }),
        ),
        ("watch", Command::Watch { forms: Vec::new() }),
        ("upkeep", Command::Upkeep),
        ("stack", Command::Stack),
        ("settled", Command::Settled),
        (
            "hosting",
            Command::Hosting(Keeping::Install {
                what: lemonfiber_core::app::Hostable::Watch,
                forms: Vec::new(),
            }),
        ),
    ]
}

/// The people this stack is for, and what is asked on their behalf.
fn over_the_household() -> Vec<(&'static str, Command)> {
    vec![
        (
            "trace",
            Command::Trace(Tracing {
                term: "anything".to_owned(),
                season: None,
                searching: true,
            }),
        ),
        ("household", Command::Household { member: None }),
        (
            "held",
            Command::Held(lemonfiber_core::app::Shelf {
                member: lemonfiber_core::app::Whom::Named("anybody".to_owned()),
                most: 25,
            }),
        ),
        ("playing", Command::Playing { member: None }),
        ("walkthrough", Command::Walkthrough { item: None }),
        (
            "explain",
            Command::Explain {
                word: "seeding".to_owned(),
            },
        ),
        ("history", Command::History),
        (
            "undo",
            Command::Undo {
                run: None,
                agreed: lemonfiber_core::app::putting_back::Agreed::Unasked,
            },
        ),
        ("stuck", Command::Stuck),
        ("boot", Command::Boot),
        ("copying", Command::Copying),
        ("queue", Command::Queue(Queueing::Heal)),
        (
            "front-door",
            Command::FrontDoor(lemonfiber_core::app::Doorway::default()),
        ),
        ("news", Command::News),
        // The verb that writes rather than the one refused outright: pairing material is
        // refused under the flag, and a replacement answering its offer is what would
        // un-pair every phone if a rehearsal carried it out.
        (
            "companion",
            Command::Companion(companion::Asked::certificate(Some("00000000".to_owned()))),
        ),
        ("outbound", Command::Outbound),
        ("provenance", Command::Provenance),
        ("catalogue", Command::Catalogue),
        // The verb rather than the read, because the read writes nothing under any
        // flag and a rehearsal of it would be proving that a listing lists.
        (
            "wiring",
            Command::Wiring(Linking::Fill(Filling {
                capability: "indexer.search".to_owned(),
                service: "nzbhydra2".to_owned(),
                reason: None,
                agreement: None,
            })),
        ),
        (
            "media-server",
            Command::Wiring(Linking::Own(Owning::LetIn(None))),
        ),
        (
            "settings",
            Command::Settings(Settling::Set {
                values: [("domain".to_owned(), "home.example".to_owned())].into(),
                agreement: None,
            }),
        ),
        (
            "credentials",
            Command::Credentials(Asking::Rotate {
                credential: "qbittorrent".to_owned(),
                agreement: None,
            }),
        ),
        ("stored", Command::Stored),
        ("clients", Command::Clients),
        (
            "invite",
            Command::Invite(Inviting {
                name: "ana".to_owned(),
                allowance: lemonfiber_core::app::Allowance::default(),
                confirm: true,
                with_code: false,
            }),
        ),
        (
            "reissue",
            Command::Reissue(Reissuing::at_the_terminal("ana".to_owned())),
        ),
        (
            "remove",
            Command::Remove {
                name: "ana".to_owned(),
                agreement: Some("00000000-00000000-00000000".to_owned()),
            },
        ),
    ]
}

/// What this machine keeps, and the commands that take it away or put it back.
fn over_what_this_machine_keeps() -> Vec<(&'static str, Command)> {
    vec![
        (
            "forget",
            Command::Forget {
                confirm: true,
                unseen: None,
            },
        ),
        (
            "uninstall",
            Command::Uninstall(Removing {
                tier: lemonfiber_core::uninstall::Tier::Configuration,
                confirm: true,
                agreement: None,
                waiting: Waiting::Never,
            }),
        ),
        (
            "space",
            Command::Space(lemonfiber_core::app::Reclaiming {
                agreement: Some("anything".to_owned()),
                only: Vec::new(),
            }),
        ),
        (
            "stop-seeding",
            Command::StopSeeding(LettingGo {
                download: "anything".to_owned(),
                agreement: None,
            }),
        ),
        (
            "bandwidth",
            Command::Bandwidth(BandwidthAsked {
                down: Some("20".to_owned()),
                ..BandwidthAsked::default()
            }),
        ),
        // The pause rather than the resume: a rehearsal of either asks each client what
        // it is doing, and the pause is the one whose rehearsal would cost a household
        // its evening if it leaked through.
        (
            "downloads",
            Command::Downloads(lemonfiber_core::app::Downloading {
                asked: lemonfiber_core::bandwidth::Pausing::Pause,
                offer: None,
            }),
        ),
        ("seed", Command::Seed),
        ("adopt", Command::Adopt),
        (
            "reset",
            Command::Reset {
                agreement: Some("00000000-00000000".to_owned()),
            },
        ),
        (
            "update",
            Command::Update(lemonfiber_core::update::run::Asked {
                approved: Vec::new(),
                service: None,
                confirm: true,
                underway: lemonfiber_core::update::run::Underway::Unsaid,
                offer: None,
            }),
        ),
        ("backup", Command::Backup { service: None }),
        // The one write under `plugin`, and the shape a rehearsal most easily gets
        // wrong: everything before the write settles what the install decides, so a
        // handler reading the flag late would have the record on disk before it
        // decided not to write one.
        (
            "plugin",
            Command::Plugins(plugins::Asked::Install {
                signers: Vec::new(),
                source: lemonfiber_core::plugin::Source::Path(a_plugin_source().to_path_buf()),
                consent: plugins::Consent::default(),
            }),
        ),
        (
            "plugin",
            Command::Authoring(lemonfiber_core::app::authoring::Asked::Record {
                path: a_plugin_source().to_path_buf(),
                taking: lemonfiber_core::plugin::Retaking::default(),
            }),
        ),
        (
            "support",
            Command::Support(Gathering {
                write: true,
                wanted: lemonfiber_core::bundle::run::Wanted::default(),
                dest: lemonfiber_core::app::support::Destination::Kept,
            }),
        ),
        (
            "restore",
            Command::Restore(Restoring {
                archive: lemonfiber_core::app::restore::Kept::Named("anything".to_owned()),
                repoint: false,
                consent: lemonfiber_core::app::restore::Consent::Standing,
            }),
        ),
        ("setup", Command::Setup(SetupAction::Apply)),
    ]
}

/// The commands no subcommand of its own carries, driven all the same.
///
/// The dashboard and the web surface reach these, and both hand the core the same
/// context the command line does — so a rehearsal of one is a rehearsal, and there
/// is no reason for them to be the only ones nothing asks.
pub(super) fn beyond_the_command_line() -> Vec<(&'static str, Command)> {
    vec![
        (
            "preview",
            Command::Preview {
                forms: vec!["library".to_owned()],
            },
        ),
        (
            "start",
            Command::Start {
                forms: Vec::new(),
                services: Vec::new(),
            },
        ),
        (
            "halt",
            Command::Halt(lemonfiber_core::app::Halting {
                forms: Vec::new(),
                services: Vec::new(),
                wait: lemonfiber_core::app::Waiting::Never,
            }),
        ),
        (
            "config-get",
            Command::ConfigGet {
                key: "DATA_ROOT".to_owned(),
            },
        ),
        ("config-show", Command::ConfigShow),
        ("glossary", Command::Glossary),
        ("archives", Command::Archives),
        ("quality-upgrade", Command::QualityUpgrade { confirm: true }),
        (
            "quality-music",
            Command::QualityMusic {
                format: lemonfiber_core::audio::Format::Lossless,
            },
        ),
        ("allowing", Command::Allowing(Chosen::default())),
        (
            "deciding",
            Command::Deciding(Decision {
                request: lemonfiber_core::collected::Reference::Filed(1),
                answer: lemonfiber_core::app::Answer::LetThrough,
            }),
        ),
        ("expiring", Command::Expiring(Arranged::After(30))),
        (
            "handoff",
            Command::Handoff {
                name: "ana".to_owned(),
            },
        ),
        // `up --at-boot` is a flag rather than a subcommand, so the sample above
        // cannot reach it — and it is the one command here that writes three records
        // of its own, which is exactly the shape a rehearsal gets wrong.
        ("at-boot", Command::AtBoot),
        ("self-update", Command::SelfUpdate { to: None }),
        (
            "repair",
            Command::Repair {
                consent: lemonfiber_core::repair::run::Consent::Standing,
                disruptive: false,
            },
        ),
        // The other half of `undo`. Naming a run reaches a different function from
        // naming none — one reads the journal for the last repair, the other for the
        // run a stamp names — and only the second judges the whole run before acting.
        (
            "undo-a-named-run",
            Command::Undo {
                run: Some(Instant::from_seconds(1_785_369_600)),
                agreed: lemonfiber_core::app::putting_back::Agreed::Unasked,
            },
        ),
        // The read half of a support bundle, which is what a rehearsal of the writing
        // half becomes. Driven under its own name so a failure says which of the two
        // wrote something.
        (
            "support-described",
            Command::Support(Gathering {
                write: false,
                wanted: lemonfiber_core::bundle::run::Wanted::default(),
                dest: lemonfiber_core::app::support::Destination::Kept,
            }),
        ),
        // Answering a setup question, which writes the resumable progress file — the
        // one write in the configuration home that no other sample here reaches.
        (
            "setup-answer",
            Command::Setup(SetupAction::Answer(
                lemonfiber_core::wizard::Answer::Protocols(Protocols::both()),
            )),
        ),
    ]
}
