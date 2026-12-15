//! The actions about the automations a stack runs that carry an announce line to replay.

/// The actions whose command carries a line: what the household's line carries, and the
/// announce line a replay decides.
pub const TAKES_LINE: &[&str] = &["bandwidth", "announce-replay"];

/// The action whose command carries the tracker an announce line was announced on.
pub const TAKES_TRACKER: &[&str] = &["announce-replay"];

/// The action whose command carries the one filter an announce line is held against.
pub const TAKES_FILTER: &[&str] = &["announce-replay"];

/// The action whose command carries whether a member's viewing history is hidden.
pub const TAKES_HIDDEN: &[&str] = &["watched-hide"];
