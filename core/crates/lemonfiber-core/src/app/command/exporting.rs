//! Writing what the log viewer shows, or the lines a selection reads, into a file of its
//! own.

use crate::logs::Level;

/// What an export holds, and so where it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exporting {
    /// What the log viewer is showing, to be redacted and written beside where it was run.
    Shown {
        /// The lines as the viewer shows them, one per line.
        text: String,
        /// How many exports this viewer has asked for, this one included.
        written: usize,
    },
    /// The lines a selection reads, read by the core itself, redacted and written beneath
    /// the stack's directory.
    Selected(Selecting),
}

/// Which lines an export the core reads holds: the lines `GET /api/logs` reads for the
/// same forms, services and tail, narrowed as the log viewer narrows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selecting {
    /// The forms whose services are read; empty reads every service.
    pub forms: Vec<String>,
    /// The services read; empty reads every service.
    pub services: Vec<String>,
    /// How many of each service's latest lines are read.
    pub tail: u32,
    /// The least severity a line declares to be kept, where one is asked for.
    pub least: Option<Level>,
    /// Text a line contains, regardless of case, to be kept, where some is asked for.
    pub text: Option<String>,
}
