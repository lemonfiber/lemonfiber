//! What a log line says about itself.
//!
//! Nineteen services written by nineteen strangers, each announcing severity its own
//! way — `[Warn]`, `WARN`, `level=error`, `::INFO::`. An operator scanning for the
//! one line that matters should not have to know which service spells it which way,
//! so where a line declares its own severity it is read and normalised.
//!
//! Where it does not, it passes through unclassified. That is the whole discipline
//! here: the obvious shortcut is to call everything on standard error an error, and
//! it would be wrong about most of this stack — the curator services, the tunnel and
//! the Usenet client all write ordinary progress to stderr. A viewer that paints all
//! of that red teaches an operator to ignore red, which costs them the one line the
//! colour existed for. So the stream a line arrived on is not an input here, and a
//! line that says nothing about itself is left saying nothing.
//!
//! The same discipline orders them: [`interleaved`] reads the stamp each container
//! put on its own line and never invents one for a line that has none.

use lemonfiber_ports::docker::LogLine;

pub mod viewer;

/// How bad a line says it is.
///
/// Ordered, so a filter can ask for "warnings and worse" without a table of which
/// level outranks which. Deliberately coarse: these six are what services agree
/// on, and a seventh that only one of them writes would be a level nobody could filter
/// by across the stack.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "LogLevel")]
pub enum Level {
    /// Detail a developer asked for.
    Trace,
    /// Detail beyond the ordinary account of what happened.
    Debug,
    /// The ordinary account of what happened.
    Info,
    /// Something the operator may want to know about, that did not stop the service.
    Warn,
    /// Something that failed.
    Error,
    /// Something that failed and stopped the service.
    Fatal,
}

/// What stands between the service that said a line and the line, in every file of lines:
/// the shape a support bundle's log extract takes, which its redaction is written against.
pub const SAID_BY: &str = " | ";

/// A line as every file of lines writes it, after the service that said it.
#[must_use]
pub fn attributed(service: &str, line: &str) -> String {
    format!("{service}{SAID_BY}{line}")
}

impl Level {
    /// Every severity, least first.
    pub const ALL: [Self; 6] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
        Self::Fatal,
    ];

    /// The severity a surface's word names, or nothing where it names none.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.word() == word)
    }

    /// The word a surface shows, in one case so two services agreeing about severity
    /// look like they agree.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }
}

/// One line of output from one service, and how bad it says it is.
///
/// What a machine-readable surface hands on, rather than the engine's line alone, so
/// a consumer can mark the lines that say they failed, or find the first of them,
/// without reading the text for itself — a second reading of severity would be a
/// second answer, and the two would disagree about some service's spelling.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "LogLine")]
pub struct Line {
    /// The line as the engine handed it on.
    #[serde(flatten)]
    pub said: LogLine,
    /// How bad the line says it is, in one lowercase word.
    ///
    /// Absent where the line says nothing about itself. It is never guessed from
    /// the stream the line arrived on or from the words in it: most of this stack
    /// writes ordinary progress to standard error, and a line saying it could not
    /// find something is often a routine miss.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
}

impl From<LogLine> for Line {
    fn from(said: LogLine) -> Self {
        Self {
            level: Level::declared(&said.line),
            said,
        }
    }
}

impl Level {
    /// What severity a line declares, or nothing where it declares none.
    ///
    /// Reads the line and only the line. Not the stream it arrived on, not the service
    /// that wrote it, and not whether the word "failed" appears in a sentence — a release
    /// named `Error.404.S01E01` is not an error, and a line saying it could not find
    /// something may be a routine miss.
    ///
    /// A level is **the first word of the line**, or the word after a key that says the
    /// next one names it. That is the whole rule, and it is deliberately narrow: services
    /// put the level first because that is where a reader looks for it, so a level word
    /// anywhere else is the line talking *about* a level rather than declaring one.
    ///
    /// Timestamps do not count as words. They are the one thing that reliably comes
    /// before the level, and they are never purely alphabetic — which is also why the
    /// delimiter between them does not matter, and `|Info|`, `::INFO::`, `[Warn]` and a
    /// bare `ERROR` all read the same without a pattern per service.
    #[must_use]
    pub fn declared(line: &str) -> Option<Self> {
        let head: Vec<String> = worded(line).take(HEAD).collect();

        // `level=error`, `lvl=warn`: the key says the next word is the one that names the
        // level, so that is the word read rather than the first.
        if let Some(key) = head
            .iter()
            .position(|word| NAMES_ONE.contains(&word.as_str()))
        {
            return head.get(key + 1).and_then(|word| level(word));
        }

        head.first().and_then(|word| level(word))
    }
}

/// How many words in are still the line announcing itself rather than saying
/// something. Three: a key, its value, and one to spare.
const HEAD: usize = 3;

/// The keys that say the next word names the level.
const NAMES_ONE: [&str; 3] = ["level", "lvl", "severity"];

/// The line's words, lowercased — the purely alphabetic runs, in order.
///
/// Purely alphabetic is what excludes a timestamp without having to recognise one:
/// `2026`, `21T19` and `11Z` are not words, and neither is `S01E01`. Whatever
/// punctuation a service wraps its level in falls away as a delimiter.
fn worded(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase)
}

/// The level a bare word names, where it names one.
fn level(word: &str) -> Option<Level> {
    match word {
        "trace" | "trc" => Some(Level::Trace),
        "debug" | "dbg" | "dbug" => Some(Level::Debug),
        "info" | "inf" | "notice" => Some(Level::Info),
        "warn" | "warning" | "wrn" => Some(Level::Warn),
        "error" | "err" | "fail" => Some(Level::Error),
        "fatal" | "critical" | "crit" | "panic" => Some(Level::Fatal),
        _ => None,
    }
}

/// The same lines, with the ones that say when they were written put in order.
///
/// Logs arrive from one reader per container, so a scrollback of three services
/// arrives as three bursts rather than as one account of what happened. The engine
/// stamps each line with the container's own clock, and that stamp is the only
/// defensible ordering available: containers disagree with the host and with each
/// other, so an arrival time would be this process's opinion rather than theirs.
///
/// **A line that does not say when it was written keeps its place.** There is nowhere
/// to put it — it has no claim to be before or after anything — and moving it to one
/// end would be inventing an order rather than reading one. So the stamped lines are
/// sorted among themselves and written back into the slots they already occupied,
/// which leaves an unstamped line beside whatever it arrived next to.
///
/// Compared as text, not as instants. The engine writes RFC 3339 in UTC to a fixed
/// precision, and such strings sort lexicographically in the order the moments
/// happened — so the port's promise to carry the stamp *verbatim and unparsed* is
/// kept, and no clock library gets an opinion about somebody else's container.
///
/// Only for scrollback. A live stream cannot be sorted against lines that have not
/// arrived, and arrival order is the only order it has.
#[must_use]
pub fn interleaved(lines: Vec<LogLine>) -> Vec<LogLine> {
    let mut stamped: Vec<LogLine> = lines
        .iter()
        .filter(|line| line.stamped.is_some())
        .cloned()
        .collect();
    stamped.sort_by(|one, other| one.stamped.cmp(&other.stamped));

    let mut stamped = stamped.into_iter();
    lines
        .into_iter()
        .map(|line| match line.stamped {
            Some(_) => stamped.next().unwrap_or(line),
            None => line,
        })
        .collect()
}
