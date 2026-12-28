//! The words of a text and of a value, spelled so that one is found in the other.
//!
//! Case, accents, punctuation and the escapes of an address all fall away, so a title reads
//! the same in a sentence, in a release name and in a link. A character of a script written
//! without spaces between its words is a word by itself.

/// Each letter written with a mark, by the letters it reads as without one.
const FOLDED: [(&str, &str); 24] = [
    ("a", "àáâãäåāăą"),
    ("ae", "æ"),
    ("c", "çćĉċč"),
    ("d", "ďđð"),
    ("e", "èéêëēĕėęě"),
    ("g", "ĝğġģ"),
    ("h", "ĥħ"),
    ("i", "ìíîïĩīĭįı"),
    ("j", "ĵ"),
    ("k", "ķ"),
    ("l", "ĺļľŀł"),
    ("n", "ñńņňŉ"),
    ("o", "òóôõöøōŏő"),
    ("oe", "œ"),
    ("r", "ŕŗř"),
    ("s", "śŝşšș"),
    ("ss", "ß"),
    ("t", "ţťŧț"),
    ("th", "þ"),
    ("u", "ùúûüũūŭůűų"),
    ("w", "ŵ"),
    ("y", "ýÿŷ"),
    ("z", "źżž"),
    ("", "\u{307}"),
];

/// The characters of scripts whose words have no boundary to look for: Thai, Lao, Burmese,
/// Korean, Khmer, Japanese and Chinese.
const UNSPACED: [(char, char); 13] = [
    ('\u{0e00}', '\u{0eff}'),
    ('\u{1000}', '\u{109f}'),
    ('\u{1100}', '\u{11ff}'),
    ('\u{1780}', '\u{17ff}'),
    ('\u{3040}', '\u{30fa}'),
    ('\u{30fc}', '\u{30ff}'),
    ('\u{3105}', '\u{312f}'),
    ('\u{3400}', '\u{4dbf}'),
    ('\u{4e00}', '\u{9fff}'),
    ('\u{ac00}', '\u{d7af}'),
    ('\u{f900}', '\u{faff}'),
    ('\u{ff66}', '\u{ff9d}'),
    ('\u{20000}', '\u{3ffff}'),
];

/// What may stand between two words of one name.
const JOINING: &str = " ._-+:,'’!?()[]/*·・";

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

/// Every word of `text`, in order.
pub(super) fn words(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut open: Option<Word> = None;
    let mut from = 0;
    while let Some((one, length)) = next(text, from) {
        let to = from + length;
        if one.is_alphanumeric() && !unspaced(one) {
            let word = open.get_or_insert_with(|| Word {
                text: String::new(),
                from,
                to,
            });
            word.to = to;
            folded(one, &mut word.text);
        } else if let (Some(word), true) = (open.as_mut(), marking(one)) {
            word.to = to;
        } else {
            words.extend(open.take());
            if one == '&' || unspaced(one) {
                let text = if one == '&' {
                    "and".to_owned()
                } else {
                    one.to_string()
                };
                words.push(Word { text, from, to });
            }
        }
        from = to;
    }
    words.extend(open);
    words
}

/// Whether `between` two words leaves them words of one name.
pub(super) fn joins(between: &str) -> bool {
    let mut from = 0;
    let mut counted = 0;
    while let Some((one, length)) = next(between, from) {
        counted += 1;
        if counted > JOINED_BY || !JOINING.contains(one) {
            return false;
        }
        from += length;
    }
    true
}

/// Whether `one` is a character of a script whose words have no boundary to look for.
pub(super) fn unspaced(one: char) -> bool {
    !one.is_ascii()
        && UNSPACED
            .iter()
            .any(|(first, last)| (*first..=*last).contains(&one))
}

/// Whether `one` is a mark written over the letter before it.
fn marking(one: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&one)
}

/// The character `text` holds at `from`, an address's escape read as what it stands for, and
/// how many bytes it takes.
fn next(text: &str, from: usize) -> Option<(char, usize)> {
    let rest = text.get(from..)?;
    let one = rest.chars().next()?;
    Some(
        escaped(rest)
            .filter(|_| one == '%')
            .unwrap_or((one, one.len_utf8())),
    )
}

/// The character the escape at the start of `rest` stands for, and how many bytes it takes.
fn escaped(rest: &str) -> Option<(char, usize)> {
    let width = match byte(rest)?.leading_ones() {
        0 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        _ => return None,
    };
    let bytes: Option<Vec<u8>> = (0..width)
        .map(|at| rest.get(at * 3..).and_then(byte))
        .collect();
    let one = String::from_utf8(bytes?).ok()?.chars().next()?;
    Some((one, width * 3))
}

/// The byte the escape at the start of `text` stands for.
fn byte(text: &str) -> Option<u8> {
    u8::from_str_radix(text.strip_prefix('%')?.get(..2)?, 16).ok()
}

/// Add `one` to `spelled` without its case or its accent.
fn folded(one: char, spelled: &mut String) {
    if one.is_ascii() {
        spelled.push(one.to_ascii_lowercase());
        return;
    }
    for low in one.to_lowercase() {
        match FOLDED.iter().find(|(_, written)| written.contains(low)) {
            Some((plain, _)) => spelled.push_str(plain),
            None => spelled.push(low),
        }
    }
}
