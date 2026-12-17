//! What a read request asks for, and which command answers it.
//!
//! A read is named by the path it is served at, and the name is turned into one of
//! the core's own commands. That translation is the read half of what
//! [`crate::actions`] does for the writes, and it is here rather than inside each
//! endpoint for the same reason: a surface that assembled a command of its own
//! could ask for something no other surface can ask for.
//!
//! The endpoints and the commands do not count the same, and the mismatch runs both
//! ways. `status` and `services` are one reading of what is running, whole and
//! narrowed; `storage` is the group of checks the narrowing parameter also reaches.
//! `forms`, `config` and `explain` go the other way and are one name over two
//! commands each, because the command line spells each of them as one request that
//! forks on whether something was named. `backups` is the same fork read from the
//! other side: `lemonfiber restore` with nothing named lists what there is to restore
//! from, and this is the half of that word a browser asks for on its own, because the
//! other half is a write and writes are asked for elsewhere. `front-door` counts the
//! plainest way of all — one name, one command, and no parameter to fork on.
//!
//! Only the flags that read are here. Narrowing a diagnosis is a parameter; running
//! the checks that disturb a running system and accepting a warning both change
//! something and belong where changes are asked for.
//!
//! Two reads have no command below, because they reach none. `/api/logs` opens a
//! stream and renders a document per line, or hands back a name for a follow that
//! will not end; `/api/bundle/{name}` answers with a file, which no envelope holds.
//! Both are named here all the same, because both are asked at a door this table
//! guards and [`asked`] holds every read to the parameters it takes — including the
//! ones that take none.

mod asked;
mod automating;
mod naming;
mod wanted;

pub use automating::{ANNOUNCE, AUTOMATIONS, CLEANUP, CROSS_SEED, METRICS, METRICS_DASHBOARD};
pub use automating::{PLAYBACK_STATS, WATCHED};
pub(crate) use naming::{askable, THE_STACK, THIS_BINARY};
use naming::{
    askable_kinds, channels, diagnosing, following, guide, household, moving, narrowed, part_way,
    removing, scored, setting, shelf, titled, watching,
};

/// How much of a shelf a read answers with, and the most it ever will.
///
/// Published so the command line takes the same two numbers rather than restating
/// them: a terminal and a browser looking at one household must not come to show two
/// different shelves, and a number written down twice drifts the first time one of
/// them moves.
pub use naming::{A_SHELF, MOST_AT_ONCE};

use lemonfiber_core::app::plugins::Asked as Installing;
use lemonfiber_core::app::{
    AlertAction, Asking, BandwidthAsked, Command, Keeping, Linking, MigrateAction, Queueing,
    Settling, SubtitlesAction,
};
use lemonfiber_core::doctor::{Category, Narrowing};
use lemonfiber_core::notify::configuring::Asked as Notifying;
use lemonfiber_error::Problem;

use crate::refusal::Refusal;

pub(crate) use asked::{taken, Asked, FOLLOW, FORM, REPEATABLE, SERVICE, TAIL};
pub(crate) use naming::told;
pub use wanted::Wanted;

/// The versions in play: this binary, the stack it operates, and the engine's.
pub const VERSION: &str = "/api/version";

/// Every form the stack declares, or what naming some of them would come to.
pub const FORMS: &str = "/api/forms";

/// What the whole stack is doing.
pub const STATUS: &str = "/api/status";

/// What each service is doing, narrowed to the forms that were named.
pub const SERVICES: &str = "/api/services";

/// What the diagnostic checks found, or one group of them.
pub const CHECKS: &str = "/api/checks";

/// What the checks about the disk found.
pub const STORAGE: &str = "/api/storage";

/// Who is in the household, what each may watch, and what each has asked for.
///
/// The path keeps the name it was published under. What it answers with is described
/// by the contract rather than by the path, and a published path renamed outruns its
/// own redirect.
pub const REQUESTS: &str = "/api/requests";

/// What one member can watch, as the media server answers it for them.
///
/// Beside the requests read rather than folded into it because they are different
/// questions — that one is what the household has *asked for*, this is what is already
/// here. One member at a time, and never all of them: the server applies that account's
/// age limit, blocked kinds and library access before it answers, so a single shelf for
/// everybody would be wrong for whoever it was not read as.
pub const HELD: &str = "/api/held";

/// What the media server is playing now: every session for the operator, and a
/// member's own for a member.
pub const PLAYING: &str = "/api/playing";

/// What one title on a member's shelf is, with where it and each of its episodes is
/// served at the guarded front door.
///
/// Served at its own route, because the title is named in the path rather than in the
/// query; held to every rule the other reads are.
pub const TITLE: &str = "/api/held/{id}";

/// A title's poster, as the member whose shelf holds it may see it.
pub const POSTER: &str = "/api/held/{id}/poster";

/// A title's backdrop, as the member whose shelf holds it may see it.
pub const BACKDROP: &str = "/api/held/{id}/backdrop";

/// What a member was part-way through, and how far, most recent first.
pub const WATCHING: &str = "/api/watching";

/// The live TV channels a member may watch, each with the programme on it now.
///
/// Read as the member, so a channel whose programme now is outside their limits is left
/// out and a member whose account may not watch live TV is answered none.
pub const CHANNELS: &str = "/api/channels";

/// The live TV channels a member may watch with their programmes across the guide window,
/// read as the member, so whatever is outside their limits is left out.
pub const GUIDE: &str = "/api/guide";

/// One page of a member's search for titles the house does not hold yet, under their
/// limits.
///
/// Named for what it answers rather than for searching: what a member is shown is what
/// they may ask for, and a title outside their limits is never on it at all.
pub const ASKABLE: &str = "/api/askable";

/// Which kinds a member may ask for now, each with the units it is asked for in.
pub const ASKABLE_KINDS: &str = "/api/askable/kinds";

/// The poster of a title a member's search found, fetched by the core and handed to that
/// member alone, so their client never reaches the catalogue.
pub const ASKABLE_POSTER: &str = "/api/askable/{id}/poster";

/// The cover of an ask for music or books the core keeps, named by its reference, fetched
/// by the core and handed to the member who made it or to whoever runs the house.
pub const REQUEST_POSTER: &str = "/api/requests/{reference}/poster";

/// What this machine keeps running when no terminal is open.
pub const HOSTING: &str = "/api/hosting";

/// The one address to hand somebody who lives here.
pub const FRONT_DOOR: &str = "/api/front-door";

/// How the stack runs without lemonfiber.
pub const STACK: &str = "/api/stack";

/// What setup settled, and whether this stack is set up.
pub const SETTLED: &str = "/api/settled";

/// What is still coming down inside what a stop of the named forms and services would
/// stop, which that stop would interrupt.
///
/// Named for what it answers rather than for a command: the command line asks it inside
/// `down`, before it stops anything, and has no word of its own for it.
pub const IN_FLIGHT: &str = "/api/in-flight";

/// How the run answering serves this surface: its port, whether it is encrypted and on
/// the network, the name it answers to, and the certificate it presents as that
/// certificate describes itself.
///
/// Read from what the run settled when it began, so asking makes, replaces and writes
/// nothing.
pub const SERVED: &str = "/api/served";

/// The back-ends the stack delivers its alerts to, the operator's alone.
pub const NOTIFY: &str = "/api/notify";

/// The ways a member may be told that something they asked for is ready.
pub const NOTIFY_MINE: &str = "/api/notify/mine";

/// What a surface can mark as new, newest first within each kind.
pub const NEWS: &str = "/api/news";

/// Where one item is, followed by the words a person would name it with.
pub const TRACE: &str = "/api/trace";

/// The items whose downloads have stopped.
pub const STUCK: &str = "/api/stuck";

/// The subtitle finder: where it stands, the language profile, each provider, each item
/// missing a wanted language, and the proof of its wiring.
pub const SUBTITLES: &str = "/api/subtitles";

/// The household's subtitle languages, each by its name alone, as a member flagging a
/// subtitle is offered them.
pub const SUBTITLE_LANGUAGES: &str = "/api/subtitles/languages";

/// When this machine last started, and what the run after it came to.
pub const BOOT: &str = "/api/boot";

/// The walkthrough worth offering this stack, or what is missing before one is: read,
/// never started.
pub const WALKTHROUGH_OFFER: &str = "/api/walkthrough/offer";

/// What the outside watcher sees, beside what each of its monitors covers.
pub const WATCHER: &str = "/api/watcher";

/// The backup or restore running on this machine now, or none.
pub const COPYING: &str = "/api/copying";

/// What the download queue holds that is wedged, and what the newest healing runs did.
pub const QUEUE: &str = "/api/queue";

/// Every setting, or one of them by name, with credentials withheld.
pub const CONFIG: &str = "/api/config";

/// The quality choice in force, what each preset means, and what it costs.
pub const QUALITY: &str = "/api/quality";

/// What one of this product's words means, or every word there is to ask about.
pub(crate) const EXPLAIN: &str = "/api/explain";

/// Everything that leaves this machine, and what refusing each of it costs.
///
/// Named for what it lists rather than for the direction of any one request: what
/// an operator wants from this page is the whole of what goes out, lemonfiber's own
/// and the stack's, told apart.
pub const OUTBOUND: &str = "/api/outbound";

/// Where each service in this stack comes from, and under what licence.
///
/// The read that turns an assurance into something checkable: a page can say a stack
/// is open source, and only this can hand somebody the identifier, the project and
/// the exact image to go and see for themselves.
pub const PROVENANCE: &str = "/api/provenance";
/// What each service in this stack is for, and what became of the ones that went.
///
/// The read that answers the question a list of nineteen names raises and cannot
/// settle: a page can print `bazarr` beside `prowlarr`, and only this can say which of
/// them an operator would miss.
pub const CATALOGUE: &str = "/api/catalogue";

/// Everything lemonfiber keeps on this machine, where each thing is and why.
///
/// The read a browser is least able to answer for itself: a page has no filesystem
/// in front of it and cannot see the host at all.
pub const STORED: &str = "/api/stored";

/// Where this copy of lemonfiber stands, and what moving it would come to.
///
/// A read and never a replacement: what it answers with is the exact command for
/// whichever tool owns the copy that is running, which is a thing a browser can put in
/// front of somebody and never a thing this surface carries out. It takes the version
/// to move to, which is the one question a downgrade asks.
pub const UPDATE: &str = "/api/update";

/// Every credential this stack holds, with none of their values.
pub const CREDENTIALS: &str = "/api/credentials";

/// What the operator is told about, and what each preset means.
///
/// The reading only. Changing it is an act on what reaches somebody, so it belongs
/// behind a named action rather than a door a browser opens by asking.
pub const ALERTS: &str = "/api/alerts";

/// What is already on this machine, before anything is proposed.
///
/// The survey only. Adopting, standing beside, or replacing an existing setup are acts
/// on somebody's own stack, so each belongs behind a named action rather than a door.
pub const MIGRATION: &str = "/api/migration";

/// Everything lemonfiber changed, and how far each could be put back.
///
/// The record only. Putting a change back is an act on a running stack, so it belongs
/// behind a named action rather than a door a browser opens by asking.
pub const HISTORY: &str = "/api/history";

/// Where the disk stands, where the room went, and what could be got back.
///
/// A read rather than the action of the same name, and the two answer with the same
/// document: the accounting is what a browser is shown, and what a browser agrees
/// to afterwards is what the accounting named. A read never removes anything, so
/// this one reaches the command with nothing confirmed.
pub const SPACE: &str = "/api/space";

/// What taking lemonfiber off this machine would come to, at one of four removals.
///
/// A read rather than the action of the same name, and the two answer with the same
/// document: the listing is what a browser is shown, and what a browser agrees to
/// afterwards is what the listing named. A read never removes anything, so this one
/// reaches the command with nothing confirmed.
pub const UNINSTALL: &str = "/api/uninstall";

/// How the line is shared, what that costs, and whether the clients keep to it.
///
/// A read rather than the action of the same name, and the two answer with the same
/// document. It takes nothing: a read never declares a limit, so this one reaches
/// the command with nothing asked of it, and the action beside it is where a
/// declaration goes.
pub const BANDWIDTH: &str = "/api/bandwidth";

/// Every plugin installed on this machine, and what each install decided.
///
/// The reading half of the word. Installing, updating and removing one are acts on a
/// running stack, so each belongs behind a named action rather than a door a browser
/// opens by asking.
pub const PLUGINS: &str = "/api/plugins";

/// What the plugin catalogue offers to install, from its verified index.
///
/// The operator's alone, as installing is: a key and a member are refused.
pub const PLUGIN_CATALOGUE: &str = "/api/plugins/catalogue";

/// What this stack wires to what, how each link was settled, and what nothing fills.
///
/// The reading half again. Choosing which service fills a capability is a setting
/// changed and journalled, so it is asked for at the door changes are asked for.
pub const WIRING: &str = "/api/wiring";

/// Every setting and secret the services read, and no secret's value.
///
/// The operator's alone, and the reading half: changing one is asked for at the door
/// changes are asked for.
pub const SETTINGS: &str = "/api/settings";

/// Which app to watch on, for each kind of device somebody in the house has.
///
/// The same answer on every machine — the client landscape belongs to the
/// platforms rather than to this stack — which is why it takes nothing and reads
/// nothing. A browser wants it because the person deciding is often the one
/// already looking at a screen.
pub const CLIENTS: &str = "/api/clients";

/// The backup archives this machine has kept, by the names they were written under.
///
/// Named for what it lists rather than for the command it reaches: what these are
/// to an operator is their backups, and what they are to the core is the archives
/// it keeps. The listing is the half of a restore that comes before naming one — a
/// browser has no filesystem to look in, so a name it could not be told is a name
/// it cannot use.
pub(crate) const BACKUPS: &str = "/api/backups";

/// What the services are saying, one document a line — or, where it was asked to
/// keep reading, a name for work that will not end and lines that arrive elsewhere.
pub const LOGS: &str = "/api/logs";

/// One support bundle this run kept, handed over whole.
pub const BUNDLE: &str = "/api/bundle/{name}";

/// The reads a name reaches, in the order the endpoints declare them.
///
/// What another surface may ask for by name. A surface reaching past this list
/// would be asking the core something no browser can ask it, which is the whole
/// arrangement this exists to prevent.
pub const OFFERED: &[&str] = &[
    VERSION,
    FORMS,
    STATUS,
    SERVICES,
    CHECKS,
    STORAGE,
    REQUESTS,
    HELD,
    TITLE,
    METRICS_DASHBOARD,
    WATCHING,
    CHANNELS,
    GUIDE,
    ASKABLE,
    ASKABLE_KINDS,
    PLAYING,
    HOSTING,
    FRONT_DOOR,
    STACK,
    SETTLED,
    IN_FLIGHT,
    SERVED,
    NOTIFY,
    NOTIFY_MINE,
    NEWS,
    TRACE,
    STUCK,
    AUTOMATIONS,
    SUBTITLES,
    SUBTITLE_LANGUAGES,
    CROSS_SEED,
    ANNOUNCE,
    PLAYBACK_STATS,
    CLEANUP,
    METRICS,
    WATCHED,
    BOOT,
    WALKTHROUGH_OFFER,
    WATCHER,
    COPYING,
    QUEUE,
    CONFIG,
    QUALITY,
    EXPLAIN,
    BACKUPS,
    OUTBOUND,
    PROVENANCE,
    CATALOGUE,
    STORED,
    UNINSTALL,
    SPACE,
    BANDWIDTH,
    CLIENTS,
    ALERTS,
    CREDENTIALS,
    MIGRATION,
    HISTORY,
    UPDATE,
    PLUGINS,
    PLUGIN_CATALOGUE,
    WIRING,
    SETTINGS,
];

/// What a read was given, or why the request cannot be read as it stands.
///
/// # Errors
///
/// Returns the refusal a caller is answered with: a parameter this read does not
/// take, or one it takes once and was given twice.
pub fn wanted(read: &str, query: Option<&str>) -> Result<Wanted, Box<Problem>> {
    Asked::read(read, query).map(|asked| asked.wanted())
}

/// The command a read names, or what to say to a request that reaches none.
///
/// # Errors
///
/// Returns the refusal a caller is answered with.
pub fn named(read: &str, given: Wanted) -> Result<Command, Refusal> {
    let Wanted {
        forms,
        services,
        member,
        defaults,
        term,
        season,
        key,
        only,
        word,
        tier,
        to,
        what,
        most,
        after,
        title,
        dashboard,
        range,
        kind,
        unit,
        release,
        media_type,
    } = given;
    match read {
        VERSION => Ok(Command::Version),
        // Naming none lists what the stack declares and naming some says what
        // starting those would come to, which is the fork `lemonfiber forms` takes
        // on the same word.
        FORMS if forms.is_empty() => Ok(Command::Forms),
        FORMS => Ok(Command::Preview { forms }),
        STATUS => Ok(Command::Status { forms: Vec::new() }),
        SERVICES => Ok(Command::Status { forms }),
        CHECKS => narrowed(only.as_deref()).ok_or(Refusal::NoSuchGroup),
        STORAGE => Ok(diagnosing(Narrowing::Category(Category::Storage))),
        REQUESTS => household(member, defaults.as_deref()),
        HELD => shelf(member, defaults.as_deref(), most),
        PLAYING => watching(member),
        TITLE => titled(member, defaults.as_deref(), title),
        WATCHING => part_way(member, most),
        CHANNELS => channels(member),
        GUIDE => guide(member),
        ASKABLE => askable(member, term, after, kind.as_deref(), unit.as_deref()),
        ASKABLE_KINDS => Ok(askable_kinds(member)),
        HOSTING => Ok(Command::Hosting(Keeping::Read)),
        FRONT_DOOR => Ok(Command::FrontDoor(lemonfiber_core::app::Doorway::default())),
        STACK => Ok(Command::Stack),
        SETTLED => Ok(Command::Settled),
        IN_FLIGHT => Ok(Command::InFlight { forms, services }),
        SERVED => Ok(Command::Serving),
        NOTIFY => Ok(Command::Notify(Notifying::List)),
        NOTIFY_MINE => Ok(Command::Notify(Notifying::Mine {
            member: member.unwrap_or_default(),
        })),
        NEWS => Ok(Command::News),
        TRACE => following(term, season.as_deref()),
        STUCK => Ok(Command::Stuck),
        METRICS_DASHBOARD => Ok(automating::dashboard(dashboard, range)),
        _ if automating::READS.contains(&read) => Ok(automating::asked(read, member)),
        SUBTITLES => Ok(Command::Subtitles(SubtitlesAction::Show)),
        SUBTITLE_LANGUAGES => Ok(Command::Subtitles(SubtitlesAction::Languages)),
        BOOT => Ok(Command::Boot),
        WALKTHROUGH_OFFER => Ok(Command::WalkthroughOffer),
        WATCHER => Ok(Command::Watcher),
        COPYING => Ok(Command::Copying),
        QUEUE => Ok(Command::Queue(Queueing::Read)),
        CONFIG => setting(key),
        QUALITY => scored(release, media_type),
        // Naming an empty word is naming one this product does not explain, and is
        // refused for that by the command rather than read as having named none.
        EXPLAIN => Ok(word.map_or(Command::Glossary, |word| Command::Explain { word })),
        BACKUPS => Ok(Command::Archives),
        OUTBOUND => Ok(Command::Outbound),
        PROVENANCE => Ok(Command::Provenance),
        CATALOGUE => Ok(Command::Catalogue),
        STORED => Ok(Command::Stored),
        // Which removal is the one thing this takes, and a name that is none of the
        // four is refused rather than read as the safest — somebody who typed a word
        // and meant it must not be given a different removal because of a spelling.
        UNINSTALL => removing(tier),
        // The reading and nothing else. What is asked here is fixed rather than taken
        // from the request, so no caller can turn this door into the one that prints a
        // credential.
        ALERTS => Ok(Command::Alerts(AlertAction::Show)),
        // The survey and nothing else, which is the only part of migration that changes
        // nothing.
        MIGRATION => Ok(Command::Migrate(MigrateAction::Survey)),
        // The record and nothing else. What could be put back is said here; asking for it
        // to be is an action.
        HISTORY => Ok(Command::History),
        CREDENTIALS => Ok(Command::Credentials(Asking::Read)),
        // The object is the whole of what tells the two apart, and naming none is
        // refused. This is where it parts company with the removal above: that one has
        // a reading which takes nothing, and here neither object is the smaller case of
        // the other.
        UPDATE => moving(what.as_deref(), to),
        // Nothing confirmed, because a read never takes anything: what this answers
        // with is the account and the offer, and the action beside it is where an
        // answer to that offer goes.
        SPACE => Ok(Command::Space(lemonfiber_core::app::Reclaiming {
            agreement: None,
            only: Vec::new(),
        })),
        // Nothing asked of it, for the same reason: what this answers with is the
        // account of the line, and the action beside it is where a limit is
        // declared.
        BANDWIDTH => Ok(Command::Bandwidth(BandwidthAsked::default())),
        CLIENTS => Ok(Command::Clients),
        // Nothing asked of either, because what is installed and what reaches what are
        // properties of the machine rather than of the caller. A record that will not
        // read is refused by the command, never answered as an empty one.
        PLUGINS => Ok(Command::Plugins(Installing::Installed)),
        PLUGIN_CATALOGUE => Ok(Command::PluginCatalogue),
        WIRING => Ok(Command::Wiring(Linking::Read)),
        SETTINGS => Ok(Command::Settings(Settling::Read)),
        _ => Err(Refusal::NoSuchRead),
    }
}
