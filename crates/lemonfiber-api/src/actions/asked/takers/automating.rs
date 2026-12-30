//! The actions about the automations a stack runs that carry an announce line to replay.

/// The actions whose command carries a line: what the household's line carries, and the
/// announce line a replay decides.
pub const TAKES_LINE: &[&str] = &["bandwidth", "announce-replay"];

/// The action whose command carries the tracker an announce line was announced on.
pub const TAKES_TRACKER: &[&str] = &["announce-replay"];

/// The action whose command carries the one filter an announce line is held against.
pub const TAKES_FILTER: &[&str] = &["announce-replay"];

/// The action whose command carries an announce filter, whole.
pub const TAKES_ANNOUNCE_FILTER: &[&str] = &["announce-filter-save"];

/// The actions whose command carries the revision an announce filter was read at.
pub const TAKES_REVISION: &[&str] = &[
    "announce-filter-save",
    "announce-filter-switch",
    "announce-filter-remove",
];

/// The action whose command carries whether an announce filter is to be on.
pub const TAKES_ENABLED: &[&str] = &["announce-filter-switch"];

/// The action whose command carries whether a member's viewing history is hidden.
pub const TAKES_HIDDEN: &[&str] = &["watched-hide"];
