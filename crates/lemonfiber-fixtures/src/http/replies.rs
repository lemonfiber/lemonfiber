//! What a scripted route answers, once or in turn.

use std::collections::VecDeque;
use std::sync::Mutex;

use super::Answer;

/// What one route answers, however many times it is asked.
pub(super) enum Replies {
    /// The same answer every time.
    Same(Answer),
    /// Each answer in turn, the last one repeating — for a route whose answer
    /// changes because something else was written. A service that reports
    /// "not set up" until setup is finished is two answers to one path, and
    /// scripting them in order says which write is supposed to change it.
    ///
    /// The last repeats rather than running out because the number of times a
    /// read happens after the change is the code's business, not the test's.
    InTurn(Mutex<VecDeque<Answer>>),
}

impl Replies {
    /// This route's answer to the request being made now.
    pub(super) fn answer(&self) -> Answer {
        match self {
            Self::Same(answer) => answer.clone(),
            Self::InTurn(remaining) => remaining.lock().map_or(Answer::Silent, |mut remaining| {
                if remaining.len() > 1 {
                    remaining.pop_front().unwrap_or(Answer::Silent)
                } else {
                    remaining.front().cloned().unwrap_or(Answer::Silent)
                }
            }),
        }
    }
}
