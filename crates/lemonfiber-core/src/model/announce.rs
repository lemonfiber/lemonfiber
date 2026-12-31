//! Announce-driven grabbing as the operator reads it: where it stands, each channel, each
//! filter, each match held, the lines left unparsed, and the proof of its wiring.

use schemars::JsonSchema;
use serde::Serialize;

use super::Proof;
use crate::instant::Instant;
use crate::ports::service::{
    AnnounceChannel, AnnounceChoices, AnnounceDestination, AnnounceFilter, AnnounceOriginal,
    AnnounceUncaught, HandedFilter, HeldMatch,
};

/// Announce-driven grabbing, and what an announce command did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AnnounceReport {
    /// Where it stands.
    pub state: AnnounceState,
    /// The watcher, by the service id it runs under.
    pub watcher: String,
    /// Whether the wiring is proved.
    pub proof: Proof,
    /// Each announce channel.
    pub channels: Vec<AnnounceChannel>,
    /// Each filter, and whether it is silent.
    pub filters: Vec<FilterRead>,
    /// Each filter lemonfiber no longer keeps with something still to do in the watcher.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leaving: Vec<FilterLeaving>,
    /// What a filter can be made of; absent where the watcher did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<AnnounceChoices>,
    /// Each match held.
    pub held: Vec<HeldMatch>,
    /// How many lines were recorded unparsed and skipped.
    pub unparsed: u64,
    /// Each download destination's credential.
    pub destinations: Vec<AnnounceDestination>,
    /// What could not be read of it, each with why, in words: absent from the rest, and not
    /// read as nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
    /// What reading the filters again came to; absent where it was not asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reloaded: Option<Reloaded>,
    /// The decision a replay came to; absent where none was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replayed: Option<Replayed>,
    /// What a change to a filter came to; absent where none was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filtered: Option<AnnounceFiltered>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    pub rehearsed: bool,
}

/// What a change to a filter came to; on a rehearsal, what it would come to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum AnnounceFiltered {
    /// It is kept.
    Kept {
        /// The id it is kept under.
        id: String,
        /// The revision it is kept at; absent on the rehearsal of a new one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<String>,
        /// Whether it takes everything its trackers announce, wanting nothing of a release.
        takes_everything: bool,
        /// The filter in the watcher's own screen it was made from; absent where it was not.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        original: Option<AnnounceOriginal>,
        /// Whether the watcher holds it so already; where not, it is kept and handed over
        /// once the watcher takes it.
        handed_over: bool,
        /// Why the watcher does not have it yet, where it is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// It was made in the watcher's own screen, and taking it over was not agreed to, so
    /// nothing is changed. Agreed to, a copy that is lemonfiber's own is made, and the
    /// original is switched off and stays in the watcher's own screen as it is.
    TakesOver {
        /// The filter in the watcher's own screen.
        original: AnnounceOriginal,
        /// How many of its settings do not come along.
        left_behind: usize,
        /// Whether the copy takes everything its trackers announce.
        takes_everything: bool,
    },
    /// It is removed.
    Removed {
        /// The id it was kept under.
        id: String,
        /// Its name.
        name: String,
        /// Whether the watcher let it go already; where not, it does once it answers.
        handed_over: bool,
        /// Why the watcher does not have it yet, where it is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Its removal was not agreed to, so it is kept.
    Unconfirmed {
        /// The id it is kept under.
        id: String,
        /// Its name.
        name: String,
    },
}

/// One filter, as the operator reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FilterRead {
    /// The filter, as the watcher answers it.
    #[serde(flatten)]
    pub filter: AnnounceFilter,
    /// Whether it is enabled and matched nothing over the silence window.
    pub silent: bool,
    /// Whether it holds no cap.
    pub unlimited: bool,
    /// Why it grabs nothing now though it is on, where what counts its cap does not answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// How lemonfiber keeps it; absent where somebody made it in the watcher's own screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<FilterKept>,
}

/// A filter lemonfiber keeps, beside how the watcher holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FilterKept {
    /// The filter, whole, as lemonfiber keeps it.
    pub rule: HandedFilter,
    /// The id it is kept under.
    pub id: String,
    /// The revision it is kept at, which a change of it names.
    pub revision: String,
    /// Whether the watcher holds it as it is kept.
    pub handed_over: bool,
    /// Why it does not, where it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// When it was last put back after somebody changed or removed it in the watcher's own
    /// screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub put_back: Option<Instant>,
    /// The filter in the watcher's own screen it was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<OriginalRead>,
}

/// The filter in the watcher's own screen one lemonfiber keeps was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct OriginalRead {
    /// The watcher's own id for it.
    pub id: String,
    /// Its name when it was taken over.
    pub name: String,
    /// How it stands now.
    pub state: OriginalState,
}

/// How the filter one was made from stands in the watcher's own screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum OriginalState {
    /// It is off, as taking it over left it.
    Off,
    /// It is still to be switched off, and the filter made from it grabs nothing until it is.
    Owed,
    /// It is on.
    On,
    /// It is not there any more.
    Gone,
    /// The watcher did not say.
    Unread,
}

/// A filter lemonfiber no longer keeps with something still to do in the watcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FilterLeaving {
    /// The id it was kept under.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Whether the watcher answered that it is gone.
    pub gone: bool,
    /// The name of the filter it was made from, where that is still to be switched on again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
}

/// Where announce-driven grabbing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum AnnounceState {
    /// The proof has not held.
    Unproven,
    /// Proved, and no channel delivered a line in the last hour.
    Ready,
    /// Proved, and a channel delivered a line in the last hour.
    Watching,
    /// A filter holds at its cap.
    Holding,
    /// A channel is disconnected, or a destination refuses its credential.
    Degraded,
    /// No channel is connected.
    Disconnected,
}

/// What reading an announce watcher's filters again came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum Reloaded {
    /// It read them, loading this many.
    Loaded {
        /// How many filters it loaded.
        filters: usize,
    },
    /// It did not read them.
    Unanswered {
        /// Why, in the watcher's words.
        why: String,
    },
}

/// The decision a replayed announce line came to, nothing grabbed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum Replayed {
    /// One filter caught it.
    Caught {
        /// The filter.
        filter: String,
    },
    /// No filter caught it.
    Uncaught {
        /// Why each did not.
        filters: Vec<AnnounceUncaught>,
    },
    /// The line could not be read.
    Unparsed,
    /// The watcher cannot decide a line without grabbing it, so none was decided.
    Unsupported {
        /// Why, in the watcher's words.
        why: String,
    },
    /// The watcher did not decide it.
    Unanswered {
        /// Why, in the watcher's words.
        why: String,
    },
}
