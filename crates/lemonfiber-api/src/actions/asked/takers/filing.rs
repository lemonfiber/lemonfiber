//! The actions whose command writes a file of the stack's own words: a support bundle and
//! an export of the services' log lines.

/// The action whose command carries what goes in a bundle.
///
/// A support run and nothing else. All four decide what the file holds — whether
/// there is a file at all, how much log to take, whether media filenames survive,
/// and which settings are printed as they are.
pub const TAKES_BUNDLING: &[&str] = &["support"];

/// The action whose command carries how many lines to read and how to narrow them.
///
/// An export of the services' log lines and nothing else. The tail is how many of each
/// service's latest lines it reads, as `GET /api/logs` reads them, and the severity and
/// the text narrow them as the log viewer does — the core reads them itself, so what a
/// file holds is never what a request sent.
pub const TAKES_SELECTING: &[&str] = &["logs-export"];
