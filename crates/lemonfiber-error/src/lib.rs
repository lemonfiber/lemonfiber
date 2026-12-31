//! The error model every crate of the workspace reports through.
//!
//! A [`Problem`] carries what happened, what it means and what to do as fields, so a problem that
//! explains nothing cannot be constructed. Every [`Code`] one can carry is declared in [`codes`].
//! Beside it are the four things every problem's wording passes through: the withholding that keeps
//! a credential out of anything an operator is shown, how a failure that survived its retries is
//! said, how a count is written in a sentence, and how a command stands in one. And [`household`],
//! which words a problem for a household member's session in place of the operator's words.
//!
//! Below `lemonfiber-ports` rather than inside it: a port reports failures in this
//! vocabulary, and the vocabulary is not itself a port.

pub mod codes;
pub mod household;
pub mod known;
pub mod plural;
mod problem;
pub mod retry;
pub mod shell;
pub mod unseen;
pub mod withheld;

pub use problem::*;
