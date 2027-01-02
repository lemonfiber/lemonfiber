//! A sentence of the adapter's own that says more than words written into it.

use std::fmt::Write as _;

use super::{may_name, said};
use crate::shared::{LARGEST, Unshared};

/// Said in place of a name that may repeat a secret.
const NAMELESS: &str = "(a name left out)";

/// One part of a sentence the adapter says as its own.
#[derive(Debug, Clone, Copy)]
pub enum Part<'p> {
    /// Words written into the adapter.
    Own(&'static str),
    /// A number: one the adapter counted, chose or was asked with, the status its upstream answered
    /// with, or the id it gives something it holds. Never a code or a PIN.
    Number(u64),
    /// A name, a host or a folder the operation was asked with, said in quotation marks. Any other text is
    /// left out, and the sentence says so.
    Asked(&'p str),
    /// Why a file the adapter shares with its upstream was not written or read, by the name written
    /// into the adapter.
    Unshared(&'static str, &'p Unshared),
}

/// The sentence `parts` make together, as the adapter's own, for a failure of any kind.
#[must_use]
pub fn sentence(parts: &[Part<'_>]) -> String {
    let mut whole = String::new();
    for part in parts {
        let _ = match part {
            Part::Own(words) => whole.write_str(words),
            Part::Number(number) => write!(whole, "{number}"),
            Part::Asked(name) if may_name(name) => write!(whole, "{name:?}"),
            Part::Asked(_) => whole.write_str(NAMELESS),
            Part::Unshared(file, why) => whole.write_str(&unshared(file, why)),
        };
    }
    said(whole)
}

/// Why `file` was not shared, without the name `why` holds.
fn unshared(file: &'static str, why: &Unshared) -> String {
    match why {
        Unshared::Named(_) => format!("{file} is not one plain file name"),
        Unshared::Linked(_) => format!("{file} is a link or not a plain file"),
        Unshared::Large(_) => format!("{file} is larger than {LARGEST} bytes"),
        Unshared::Failed(_, why) => format!("{file} could not be reached: {why}"),
    }
}
