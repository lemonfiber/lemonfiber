//! The error model every crate of the workspace reports through.
//!
//! A [`Problem`] carries what happened, what it means and what to do as fields, so a
//! problem that explains nothing cannot be constructed. Every [`Code`] one can carry
//! is declared in [`codes`]. Beside it is the withholding every problem's wording passes
//! through, which keeps a credential out of anything an operator is shown. And
//! [`household`], which words a problem for a household member's session in place of the
//! operator's words.
//!
//! Below `lemonfiber-ports` rather than inside it: a port reports failures in this
//! vocabulary, and the vocabulary is not itself a port.

pub mod codes;
pub mod household;
mod problem;
mod reason;
pub mod withheld;

pub use problem::*;
pub use reason::{Reason, Recorded};
