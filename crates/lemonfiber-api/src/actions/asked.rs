//! The arguments an action was given.
//!
//! One carrier for every action rather than one shape per action, so a caller sends
//! the field an action names and nothing else. A name the carrier does not hold is
//! refused rather than ignored: a caller who spelled `service` where `services` was
//! meant has been told, instead of watching a whole form stop.
//!
//! **Which action may be given which is next door**, in [`takers`](super::takers),
//! and the split is where this file kept growing: the carrier gains a field when a
//! request gains an argument, and the table gains a list every time — so the two
//! were crossing the line cap together while answering different questions. This one
//! says what a caller may write; that one says who may write it.

mod takers;
mod unwanted;

pub use takers::{
    TAKES_ADDRESS, TAKES_AGREED, TAKES_AGREEMENT, TAKES_ALLOWANCE, TAKES_APPROVALS, TAKES_APPROVED,
    TAKES_ARCHIVE, TAKES_BACKENDS, TAKES_BUNDLING, TAKES_CAPABILITY, TAKES_CHECK, TAKES_CODE,
    TAKES_CONSENT, TAKES_CREDENTIAL, TAKES_DECLINED, TAKES_DEVICE, TAKES_DISRUPTION,
    TAKES_DOWNLOAD, TAKES_FILTER, TAKES_FOLDER, TAKES_FORMS, TAKES_HIDDEN, TAKES_INTERRUPTING,
    TAKES_ITEM, TAKES_ITEM_ID, TAKES_KEPT, TAKES_KEY, TAKES_LANGUAGE, TAKES_LEAVING, TAKES_LINE,
    TAKES_MEDIA_TYPE, TAKES_NAME, TAKES_NARROWING, TAKES_NOW, TAKES_PASS, TAKES_PASSWORD,
    TAKES_PLUGIN, TAKES_POLICY, TAKES_PRESET, TAKES_PROGRESS, TAKES_REASON, TAKES_RECIPE,
    TAKES_REQUEST, TAKES_RUN, TAKES_SECRET, TAKES_SELECTING, TAKES_SERVER_PASSWORD, TAKES_SERVICE,
    TAKES_SERVICES, TAKES_SETTINGS, TAKES_SHARING, TAKES_SOURCE, TAKES_START_OVER, TAKES_STREAM,
    TAKES_TERM, TAKES_TIER, TAKES_TITLE, TAKES_TRACKER, TAKES_UNSEEN, TAKES_VALUE, TAKES_VALUES,
    TAKES_WAITING, TAKES_WISH,
};
pub(crate) use unwanted::{unwanted, TAKEN};

use std::collections::BTreeMap;

use lemonfiber_core::app::Waiting;
use lemonfiber_core::bundle::Filenames;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::update::run::Interrupting;
use serde::Deserialize;

/// What an `only` names: one group of checks or one check on a diagnosis, and a list of
/// categories on `space`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Only {
    /// One name.
    One(String),
    /// A list of names.
    Several(Vec<String>),
}

/// The arguments an action was given, mirroring the flags its command takes.
///
/// Its schema is what the contract publishes as each argument's type, so the type a
/// client generates is the one this deserialises.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "ActionArguments")]
pub struct Arguments {
    /// The forms to act on.
    pub forms: Vec<String>,
    /// The services to act on, leaving the rest of the form alone.
    pub services: Vec<String>,
    /// Whether anything still downloading is let finish before the stop.
    // Read from a bare word, so published as one.
    #[schemars(with = "bool", extend("default" = false))]
    pub wait: Waiting,
    /// Whether anything still downloading is interrupted, which an update asks to be told.
    #[schemars(with = "bool", extend("default" = false))]
    pub interrupt: Interrupting,
    /// The one service to act on instead of the whole stack.
    pub service: Option<String>,
    /// Who an action addressed to somebody in the household is for, as they sign in.
    pub name: Option<String>,
    /// The libraries an invitation lets them open, by the names the media server
    /// gives those libraries. Empty is every one.
    pub libraries: Vec<String>,
    /// The age above which an invitation has the media server hold things back.
    pub age_limit: Option<u32>,
    /// What is to happen to content the media server has no rating for.
    ///
    /// A word rather than a switch, because the choice has a cost either way and a
    /// switch has a default nobody can see: `block` holds unrated content back, and
    /// `allow` lets it through. Carried as it was written and read next door, so a
    /// word this build does not know is refused by name rather than falling to
    /// whichever answer the shape happened to default to.
    pub unrated: Option<String>,
    /// The configuration key to change.
    pub key: Option<String>,
    /// The secret a value is entered for, as the settings read and a service held back
    /// name it.
    pub secret: Option<String>,
    /// What to change the key to, or the value a secret is entered with, written as
    /// exactly itself and never where it is debugged.
    #[schemars(with = "Option<String>", extend("default" = null))]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub value: Option<Handed>,
    /// Each setting to change, by the name the settings read lists it under, with the
    /// value it is to hold, written as exactly itself.
    pub values: BTreeMap<String, String>,
    /// The settings to put back to their defaults, by the names the settings read lists
    /// them under.
    pub settings: Vec<String>,
    /// The credential a grant to a third-party plugin is of, by the setting the
    /// credentials read lists it under.
    pub credential: Option<String>,
    /// The quality preset, or the music format, as it is written.
    pub preset: Option<String>,
    /// The media type a quality choice applies to, or the one item a subtitle fetch is for
    /// is filed as.
    pub media_type: Option<String>,
    /// The backup to restore from, by the name it was written under.
    pub archive: Option<String>,
    /// When the run to put back was made, as the history writes it.
    pub at: Option<lemonfiber_core::instant::Instant>,
    /// Whether re-pointing to this machine's data root was accepted.
    pub repoint: bool,
    /// Whether to produce the bundle, rather than say what one would hold.
    pub write: bool,
    /// How many log lines to take from each service.
    pub logs: Option<u32>,
    /// How many of each service's latest log lines to read, as `GET /api/logs` reads them.
    pub tail: Option<u32>,
    /// The least severity a log line declares to be kept: one of the words a log line's
    /// severity is shown as.
    pub severity: Option<String>,
    /// Text a log line contains, regardless of case, to be kept.
    pub text: Option<String>,
    /// Whether media filenames are shown rather than replaced.
    // Read from a bare word, so published as one.
    #[schemars(with = "bool", extend("default" = false))]
    pub filenames: Filenames,
    /// The settings to show as they are, named as the bundle names them.
    pub reveal: Vec<String>,
    /// The group of checks, or the one check, a diagnosis is narrowed to.
    #[schemars(with = "Option<String>", extend("default" = null))]
    pub only: Option<Only>,
    /// The check a warning is being answered for.
    pub check: Option<String>,
    /// Whether the checks that disturb the running system are included.
    // Read from a bare word, so published as one.
    #[schemars(with = "bool")]
    pub disruptive: Disturbing,
    /// What was read before answering — the offer a repair's yes was read in, the
    /// listing a restore's was, what a replacement would stop — as it named itself.
    pub offer: Option<String>,
    /// The checks whose repairs were agreed to, as that offer names them.
    pub agreed: Vec<String>,
    /// Whether a cost the action would incur was agreed to in advance.
    pub confirm: bool,
    /// Whether a run-and-exit service runs at once, whether or not one of its times fell
    /// due.
    #[schemars(with = "bool", extend("default" = false))]
    pub now: Timing,
    /// The one thing to add end to end, as it would be said.
    pub item: Option<String>,
    /// What to follow, named as a person would say it.
    pub term: Option<String>,
    /// The season a followed show is narrowed to, or every season where absent.
    pub season: Option<u32>,
    /// The completed download the client is to be asked to let go, by the name both
    /// sides use.
    pub download: Option<String>,
    /// What is to happen to what the household asks for, as it is written.
    ///
    /// A word rather than a switch, for the reason `unrated` is one: there are three
    /// answers rather than two, and a word this build does not know is refused by name
    /// instead of falling to whichever arrangement the shape happened to default to.
    pub policy: Option<String>,
    /// How many requests a period allows.
    pub requests: Option<u32>,
    /// How long that period is, in days.
    pub days: Option<u32>,
    /// The request being ruled on, by the reference the household list names it with:
    /// the request service's own number (`42`), or `tv-<n>`, `movies-<n>`, `music-<n>` or
    /// `books-<n>` for an ask the core keeps.
    pub request: Option<String>,
    /// Why a request is being turned down, or why a service was chosen to fill a
    /// capability.
    pub reason: Option<String>,
    /// The capability whose filler is being chosen.
    pub capability: Option<String>,
    /// The plugin an update or a removal acts on, by the id the record of what is
    /// installed lists it under.
    pub plugin: Option<String>,
    /// The demand recipe a run asks for, by the id the plugin's reading lists it under.
    pub recipe: Option<String>,
    /// Where a plugin comes from: its name in the catalogue, its directory on this
    /// machine or the `plugin.toml` inside it, or a git repository, at a branch, tag or
    /// commit named after its last `@`.
    pub source: Option<String>,
    /// Who the operator names as signing a plugin's images: each a P-256 public key as
    /// `{"pem": …}`, or a keyless identity as `{"issuer": …, "subject": …, "repository": …}`.
    /// Checked for a source the operator names, and never applied to a plugin named from the
    /// catalogue or the bundle.
    pub signers: Vec<lemonfiber_core::plugin::Signer>,
    /// Every value a recipe would carry elsewhere that is approved, as `value@destination`,
    /// every privileged shape, as `shape@service`, and every credential granted to a
    /// plugin, as `setting@plugin`, exactly as the reading lists them.
    pub approved: Vec<String>,
    /// Every credential of another service a plugin's reading names that the operator
    /// declines, as `setting@plugin`, exactly as the reading lists it: it does not cross,
    /// and the install or update goes on without it.
    pub declined: Vec<String>,
    /// Every value the operator supplies for an input a recipe asks for, as `name=value`.
    /// What follows the `=` may be a secret, and is never repeated back.
    #[schemars(with = "Vec<String>", extend("default" = []), transform = lemonfiber_error::withheld::secret)]
    pub inputs: Vec<Handed>,
    /// Which of the four removals an uninstall was asked for.
    ///
    /// A word rather than a level, for the reason `policy` is a word: they are four
    /// decisions and not a scale, and one this build does not know is refused by
    /// name rather than falling to whichever removal the shape happened to default
    /// to — which on this subject would be a library gone.
    pub tier: Option<String>,
    /// The listing of everything lemonfiber keeps, as it named itself, that is agreed to be
    /// removed though Docker does not say whether a service still runs. An answer of its own that
    /// no other stands for.
    pub unseen: Option<String>,
    /// Which command this machine is being asked to keep running, or stop keeping.
    ///
    /// A word rather than a switch, for the reason `policy` is one: there is more than
    /// one of them, and a word this build does not know is refused by name rather than
    /// silently taken for whichever the shape happened to default to.
    pub kept: Option<String>,
    /// How much of the line downloads may take, as a share or a rate.
    ///
    /// Carried as it was written and read in the core, like `unrated` above and for
    /// the same reason: a surface that decided what `50%` meant would be a second
    /// answer to the question, and the two would part company on the first change
    /// to either — which a household would meet as an evening that went wrong on
    /// one surface and not on another.
    pub down: Option<String>,
    /// How much of it uploads may take, set apart from the download.
    pub up: Option<String>,
    /// The hours the household is awake, as `HH:MM-HH:MM` on the wall clock.
    pub active: Option<String>,
    /// What the household's line carries, as `<down>/<up>`, where the operator knows; or the
    /// announce line a replay decides, as the channel delivered it.
    pub line: Option<String>,
    /// The tracker an announce line was announced on.
    pub tracker: Option<String>,
    /// The one filter an announce line is held against, or every filter where absent.
    pub filter: Option<String>,
    /// A monthly allowance for what the stack itself moves.
    pub cap: Option<String>,
    /// What is to happen when that cap is reached, decided in advance.
    pub exceeded: Option<String>,
    /// How many minutes to lift the limits for, and no longer.
    pub unrestricted_for: Option<u64>,
    /// The id a player keeps for the device it plays on, which a grant, a browser's play
    /// and a channel opened for a browser open a session for.
    pub device: Option<String>,
    /// The thing an action is about, by its id: the title or episode a player's progress
    /// is on or a subtitle is flagged on, by the identifier the shelf lists it under, the
    /// title a member asks for, by the identifier their search listed it under, the wake a
    /// phone confirms, or the cleanup plan the operator applies, by the id drawing it answered.
    pub id: Option<String>,
    /// How far into it the member is, in whole seconds.
    pub position: Option<u64>,
    /// Whether the member finished it. Absent says nothing about finishing, which is
    /// a position like any other.
    pub ended: Option<bool>,
    /// The live stream a renewal or a stop names, as a channel opened for the member
    /// answered it.
    pub stream: Option<String>,
    /// Whether to close the live stream named rather than renew its passes.
    pub stop: Option<bool>,
    /// Whether a member's own viewing history is to be hidden, or shown again.
    pub hidden: Option<bool>,
    /// The pass a browser holds, handed back for a new one around the same session.
    #[schemars(with = "Option<String>", extend("default" = null))]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub pass: Option<Handed>,
    /// The operator password, given again with a yes that asks for it.
    #[schemars(with = "Option<String>", extend("default" = null))]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub password: Option<Handed>,
    /// The people whose accounts at a media server the operator runs go with the connection
    /// to it; everybody else keeps theirs.
    pub names: Vec<String>,
    /// Whether the connection to a media server the operator runs ends though that server does
    /// not answer or something lemonfiber made is there still.
    pub forget: Option<bool>,
    /// The address of a media server the operator runs themselves.
    pub address: Option<String>,
    /// The address the household opens that server at, where it is another.
    pub household_address: Option<String>,
    /// The SHA-256 of that server's certificate the operator agreed to, where no public
    /// authority vouches for it.
    pub certificate: Option<String>,
    /// Whether the operator agrees that the request service starts over, where the offer to
    /// connect a media server of theirs, or to disconnect it, names one that does.
    pub agree_start_over: Option<bool>,
    /// The path a media server the operator runs knows the stack's media folder under.
    pub folder_there: Option<String>,
    /// The password of the account named, at a media server the operator runs: used for one
    /// sign-in there and kept nowhere.
    #[schemars(with = "Option<String>", extend("default" = null))]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub server_password: Option<Handed>,
    /// Whether the title asked for is a series, a film, music or books, as a page of a
    /// member's search names it: `tv`, `movies`, `music` or `books`.
    pub kind: Option<String>,
    /// What is asked for within music or books, as a page of a member's search names
    /// it: `album` or `artist`, `book`, `author` or `series`. Absent asks for an album
    /// or a book.
    pub unit: Option<String>,
    /// The seasons of a series asked for. None names every season not already here or
    /// on its way.
    pub seasons: Vec<u32>,
    /// The token a page of a member's search vouched for the title asked for with, handed
    /// back as the page gave it.
    pub found: Option<String>,
    /// Each way to be told a member chooses, by the id the operator's offer lists it under.
    pub backends: Vec<String>,
    /// The curator's own id for the one item a subtitle fetch is for, as the subtitles read
    /// lists each item missing a language, filed as the media type beside it; every item
    /// missing a wanted language where absent.
    pub item_id: Option<lemonfiber_core::ports::service::CuratorId>,
    /// The language of the subtitle a member flags as wrong, as an ISO 639-1 code.
    pub language: Option<String>,
    /// The code another device's own app shows, which a member approves for their own
    /// account.
    #[schemars(with = "Option<String>", extend("default" = null))]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub code: Option<Handed>,
    /// Whether to say what the action would do and do none of it.
    ///
    /// The command line's `--dry-run`, taken by every action. It is carried on the
    /// run rather than on the command, so no command gains a field for it: an action
    /// whose command reports a rehearsal answers with that report, and one whose
    /// command cannot be rehearsed is refused with the reason the command gives.
    // Read from a bare word, so published as one.
    #[schemars(with = "bool", extend("default" = false))]
    pub dry_run: Running,
}

impl Arguments {
    /// Something for every argument any action reads, so every action reaches the
    /// command it names.
    ///
    /// For asking which command a request reaches without a request: what this carries
    /// is never carried out, and nothing about a stack is in it. Held to every action in
    /// a test, so an action that gains a required argument is given one here too.
    #[must_use]
    pub fn naming_everything() -> Self {
        Self {
            forms: vec!["library".to_owned()],
            services: vec!["media-server".to_owned()],
            service: Some("media-server".to_owned()),
            name: Some("someone".to_owned()),
            libraries: vec!["Films".to_owned()],
            age_limit: Some(12),
            unrated: Some("allow".to_owned()),
            key: Some("DATA_ROOT".to_owned()),
            secret: Some("vpn:private-key".to_owned()),
            value: Some(Handed("/srv".to_owned())),
            values: [("vpn:countries".to_owned(), "Belgium".to_owned())].into(),
            settings: vec!["vpn:countries".to_owned()],
            credential: Some("API_KEY".to_owned()),
            preset: Some("balanced".to_owned()),
            media_type: Some("tv".to_owned()),
            archive: Some("lemonfiber-full-1700000000.tar.gz".to_owned()),
            at: Some(Instant::from_seconds(1_700_000_000)),
            logs: Some(1),
            tail: Some(1),
            severity: Some("error".to_owned()),
            text: Some("disk".to_owned()),
            reveal: Vec::new(),
            only: Some(Only::One("vpn".to_owned())),
            check: Some("vpn.unprotected".to_owned()),
            disruptive: Disturbing::Included,
            offer: Some("00000000".to_owned()),
            confirm: true,
            now: Timing::AtOnce,
            agreed: vec!["vpn.unprotected".to_owned()],
            item: Some("Sintel".to_owned()),
            term: Some("Sintel".to_owned()),
            season: Some(1),
            download: Some("Sintel".to_owned()),
            policy: Some("within-a-limit".to_owned()),
            requests: Some(1),
            days: Some(1),
            request: Some("1".to_owned()),
            reason: Some("asked".to_owned()),
            capability: Some("indexer.search".to_owned()),
            tier: Some("stop".to_owned()),
            unseen: Some("00000000".to_owned()),
            kept: Some("watch".to_owned()),
            down: Some("50%".to_owned()),
            up: Some("50%".to_owned()),
            active: Some("07:00-23:00".to_owned()),
            line: Some("100MiB/10MiB".to_owned()),
            tracker: Some("tracker".to_owned()),
            filter: Some("filter".to_owned()),
            hidden: Some(true),
            cap: Some("1TiB".to_owned()),
            exceeded: Some("pause".to_owned()),
            unrestricted_for: Some(1),
            plugin: Some("komga".to_owned()),
            recipe: Some("rescan".to_owned()),
            source: Some("komga".to_owned()),
            approved: vec!["api_key@komga".to_owned()],
            inputs: vec![Handed("claim=1234".to_owned())],
            device: Some("a-phone-0123".to_owned()),
            id: Some("0123456789abcdef0123456789abcdef".to_owned()),
            position: Some(1),
            kind: Some("tv".to_owned()),
            seasons: vec![1],
            backends: vec!["home-ntfy".to_owned()],
            item_id: Some(lemonfiber_core::ports::service::CuratorId::from(1)),
            language: Some("en".to_owned()),
            code: Some(Handed("123456".to_owned())),
            address: Some(lemonfiber_core::connecting::EXAMPLE_ADDRESS.to_owned()),
            folder_there: Some("/media".to_owned()),
            server_password: Some(Handed("a-password".to_owned())),
            ..Self::default()
        }
    }
}

/// A pass handed back, a code another device shows or a password given again, never
/// written where it is debugged.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Handed(pub String);

/// Written by hand so none of them is ever in what is debugged or logged.
impl std::fmt::Debug for Handed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(lemonfiber_core::model::WITHHELD)
    }
}

/// Whether an action is carried out, or rehearsed.
///
/// A reading of the bare word a request carries, for the reason [`Disturbing`] is
/// one: `--dry-run` on a command line and `dry_run` in a request body are one word
/// that is there or is not, and which way round it reads is decided here, once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub enum Running {
    /// Carried out, which is what an action does unless asked otherwise.
    #[default]
    ForReal,
    /// Rehearsed: what it would do is said, and none of it is done.
    AsARehearsal,
}

impl From<bool> for Running {
    fn from(asked: bool) -> Self {
        if asked {
            Self::AsARehearsal
        } else {
            Self::ForReal
        }
    }
}

impl Running {
    /// Whether the run this reaches is a rehearsal.
    #[must_use]
    pub const fn rehearses(self) -> bool {
        matches!(self, Self::AsARehearsal)
    }
}

/// Whether a run-and-exit service runs when one of its times falls due, or at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub enum Timing {
    /// When one of its times falls due or a run is owed.
    #[default]
    WhenDue,
    /// At once, whether or not one of its times fell due.
    AtOnce,
}

impl From<bool> for Timing {
    fn from(asked: bool) -> Self {
        if asked {
            Self::AtOnce
        } else {
            Self::WhenDue
        }
    }
}

impl Timing {
    /// Whether the run this reaches is asked for at once.
    #[must_use]
    pub const fn at_once(self) -> bool {
        matches!(self, Self::AtOnce)
    }
}

/// Whether a run includes the checks that disturb a running system.
///
/// A reading of the bare word a surface carries rather than a fourth flag among three:
/// `--fix-disruptive` on a command line and a `disruptive` in a request body are one
/// word, and which way round it reads is decided here, once. A surface that read it the
/// other way round would drop the default route out from under a stack nobody asked it
/// to disturb.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub enum Disturbing {
    /// Not said at all, which every action but one that only disturbs reads as left out.
    #[default]
    Unsaid,
    /// Left out, because the request said so.
    Left,
    /// Included, because the operator asked for them.
    Included,
}

impl From<bool> for Disturbing {
    fn from(asked: bool) -> Self {
        if asked {
            Self::Included
        } else {
            Self::Left
        }
    }
}

impl Disturbing {
    /// Whether the command this reaches is told to include them.
    #[must_use]
    pub const fn included(self) -> bool {
        matches!(self, Self::Included)
    }

    /// Whether an action that does nothing but disturb may run: asked for, or not said.
    #[must_use]
    pub const fn allowed(self) -> bool {
        matches!(self, Self::Included | Self::Unsaid)
    }
}
