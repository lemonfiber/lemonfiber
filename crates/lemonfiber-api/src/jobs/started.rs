//! What starting long-running work answers with.
//!
//! An action that reaches the container engine or a service runs for minutes, and a
//! reply that waited for it would tie the work to whoever asked. So the reply is a
//! name for the work instead, and what happens to that request afterwards — answered,
//! abandoned, a browser tab closed — cannot reach what it started.
//!
//! A name is only an answer if it can be redeemed. The surface that hands one out
//! answers for it afterwards: what the work came to is asked for by the name, and
//! the answer is the envelope the equivalent command renders.

use serde::Serialize;

/// Work that outlives the request that started it: its name, and what it was.
///
/// The action is carried beside the name because a client holding several has to
/// tell them apart, and asking it to remember which name it gave which request is
/// asking it to keep a second copy of what this already knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Started {
    /// The name to ask what became of this work by.
    pub job: String,
    /// The action that was asked for, as it was named.
    pub action: String,
    /// What the work waits for before it can begin: another operation that holds the stack.
    /// Absent where it waits for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<String>,
}
