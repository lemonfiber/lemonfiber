//! Asking what a word of this product's means.

use super::Outcome;
use crate::error::Problem;

/// What this product's own vocabulary answers: one word, or all of them.
///
/// Two arms of the table folded into one call, the way asking for one setting and
/// asking for every setting already are. They are one question read two ways — a
/// reader who does not know a word and a reader who does not know which words there
/// are — and the answer to both comes out of the same table.
pub(super) fn worded(word: Option<&str>) -> Result<Outcome, Box<Problem>> {
    let Some(word) = word else {
        return Ok(Outcome::Glossary(crate::glossary::vocabulary()));
    };
    crate::glossary::explain(word)
        .map(|term| Outcome::Word(*term))
        .ok_or_else(|| Box::new(crate::glossary::unrecognised(word)))
}
