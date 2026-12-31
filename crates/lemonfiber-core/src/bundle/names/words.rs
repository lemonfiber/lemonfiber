//! The words of a text and of a value, spelled so that one is found in the other.
//!
//! Case, accents, punctuation, colours and the escapes of a link, a quoted text or a page
//! all fall away, so a title reads the same in a sentence, in a release name and in a link.
//! A character of a script written without spaces between its words is a word by itself.

use super::escapes::{bare, next, Reading, ESCAPE};
use super::letters::{composed, folded, marking, unspaced, within};

/// What of an ASCII text may stand between two words of one name.
const JOINING: &str = " ._-+:,'!?()[]/*";

/// What parts two words though it is none of ASCII: a quotation mark, and a line drawn
/// between two columns.
const PARTING: [(char, char); 6] = [
    ('\u{ab}', '\u{ab}'),
    ('\u{bb}', '\u{bb}'),
    ('\u{201c}', '\u{201f}'),
    ('\u{2039}', '\u{203a}'),
    ('\u{2500}', '\u{257f}'),
    ('\u{300a}', '\u{300f}'),
];

/// The most characters that may stand between two words of one name.
const JOINED_BY: usize = 3;

/// One word, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Word {
    /// How it is spelled once case and accents have fallen away.
    pub(super) text: String,
    /// Where it begins.
    pub(super) from: usize,
    /// Where it ends.
    pub(super) to: usize,
}

/// Every word of `text`, in order, read as `reading` says.
pub(super) fn words(text: &str, reading: Reading) -> Vec<Word> {
    let mut words = Vec::new();
    let mut open: Option<Word> = None;
    let mut from = 0;
    while let Some((one, length)) = next(text, from, reading) {
        let mut to = from + length;
        if one == ESCAPE && reading == Reading::Coloured {
            from = to;
            continue;
        }
        if unspaced(one) {
            let (one, ends) = whole(text, one, to, reading);
            to = ends;
            words.extend(open.take());
            words.push(Word {
                text: one.to_string(),
                from,
                to,
            });
        } else if marking(one) {
            if let Some(word) = open.as_mut() {
                word.to = to;
            }
        } else if one.is_alphanumeric() {
            let word = open.get_or_insert_with(|| Word {
                text: String::new(),
                from,
                to,
            });
            word.to = to;
            folded(one, &mut word.text);
        } else {
            words.extend(open.take());
            if one == '&' {
                words.push(Word {
                    text: "and".to_owned(),
                    from,
                    to,
                });
            }
        }
        from = to;
    }
    words.extend(open);
    words
}

/// The character `one` and those from `to` on are written as together, as the three parts
/// of a Korean syllable are, and where it ends.
fn whole(text: &str, mut one: char, mut to: usize, reading: Reading) -> (char, usize) {
    while let Some((made, length)) =
        next(text, to, reading).and_then(|(after, length)| Some((composed(one, after)?, length)))
    {
        one = made;
        to += length;
    }
    (one, to)
}

/// Whether `between` two words leaves them words of one name.
pub(super) fn joins(between: &str) -> bool {
    let between = bare(between);
    between.chars().count() <= JOINED_BY && between.chars().all(joining)
}

/// Whether `one` may stand between two words of one name.
fn joining(one: char) -> bool {
    if one.is_ascii() {
        JOINING.contains(one)
    } else {
        !one.is_control() && !within(&PARTING, one)
    }
}

/// Whether `between` two words is what stands between them where the value is `written`,
/// whatever it is and however it is spaced on its line.
pub(super) fn between_as(between: &str, written: &str) -> bool {
    let (between, written) = (bare(between), bare(written));
    let signs = signs(&between);
    between == written
        || (!signs.is_empty() && !between.contains('\n') && signs == self::signs(&written))
}

/// What of `between` can be seen, a backslash quoted once more or less as one.
fn signs(between: &str) -> Vec<char> {
    let mut signs: Vec<char> = between.chars().filter(|one| !one.is_whitespace()).collect();
    signs.dedup_by(|one, before| one == before && *one == '\\');
    signs
}
