//! The words of a text and of a value, spelled so that one is found in the other.
//!
//! Case, accents, punctuation, colours and the escapes of an address or a quoted text all
//! fall away, so a title reads the same in a sentence, in a release name and in a link. A
//! character of a script written without spaces between its words is a word by itself.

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

/// What begins an instruction to a terminal.
const ESCAPE: char = '\u{1b}';

/// What begins the same instruction as one character.
const INTRODUCED: char = '\u{9b}';

/// How a text is read where it can be read more than one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reading {
    /// A backslash and what follows it is one character, and a colour parts two words.
    Quoted,
    /// A backslash is a backslash, as in a path.
    Literal,
    /// A colour stands inside a word.
    Coloured,
}

impl Reading {
    /// Each way `text` can be read.
    pub(super) fn of(text: &str) -> impl Iterator<Item = Self> {
        let quoted = text.contains('\\');
        let coloured = quoted || text.contains([ESCAPE, INTRODUCED]);
        [
            Some(Self::Quoted),
            quoted.then_some(Self::Literal),
            coloured.then_some(Self::Coloured),
        ]
        .into_iter()
        .flatten()
    }
}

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
        let to = from + length;
        if one == ESCAPE && reading == Reading::Coloured {
            from = to;
            continue;
        }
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
    let between = said(between);
    between.chars().count() <= JOINED_BY && between.chars().all(|one| JOINING.contains(one))
}

/// `text` as it reads once its colours are gone and what is escaped in it stands for itself.
pub(super) fn said(text: &str) -> String {
    let mut said = String::with_capacity(text.len());
    let mut from = 0;
    while let Some((one, length)) = next(text, from, Reading::Quoted) {
        if one != ESCAPE {
            said.push(one);
        }
        from += length;
    }
    said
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

/// The character `text` holds at `from`, an escape read as what it stands for and a colour
/// as [`ESCAPE`], and how many bytes it takes.
fn next(text: &str, from: usize, reading: Reading) -> Option<(char, usize)> {
    let rest = text.get(from..)?;
    let one = rest.chars().next()?;
    let whole = match one {
        '%' => escaped(rest),
        '\\' if reading != Reading::Literal => quoted(rest),
        _ => None,
    };
    let (one, length) = whole.unwrap_or((one, one.len_utf8()));
    let after = rest.get(length..).unwrap_or_default();
    Some(match one {
        INTRODUCED => (ESCAPE, length + instructed(after)),
        ESCAPE => {
            let instruction = after.strip_prefix('[').map(|told| 1 + instructed(told));
            (ESCAPE, length + instruction.unwrap_or_default())
        }
        _ => (one, length),
    })
}

/// How many bytes of `told` say what a terminal is to do, up to and with the letter that
/// ends it.
fn instructed(told: &str) -> usize {
    let settings = told
        .bytes()
        .take_while(|one| (b' '..=b'?').contains(one))
        .count();
    let ends = told
        .as_bytes()
        .get(settings)
        .is_some_and(|one| (b'@'..=b'~').contains(one));
    settings + usize::from(ends)
}

/// The character the backslashes at the start of `rest` and what follows them stand for,
/// and how many bytes they take: a text quoted twice has two where one quoted once has one.
fn quoted(rest: &str) -> Option<(char, usize)> {
    let after = rest.trim_start_matches('\\');
    let slashes = rest.len() - after.len();
    let one = after.chars().next()?;
    let (one, length) = match one {
        'u' | 'x' => numbered(after, slashes)?,
        'e' => (ESCAPE, 1),
        '0' => after
            .strip_prefix("033")
            .map_or(('\0', 1), |_| (ESCAPE, "033".len())),
        'n' | 'r' | 't' | 'b' | 'f' | 'v' | 'a' => ('\n', 1),
        one if one.is_ascii_punctuation() => (one, 1),
        _ => return None,
    };
    Some((one, slashes + length))
}

/// The character `after` a backslash names by its number, as `u00e9`, `u{e9}` or `xe9`, and
/// how many bytes that takes. One above the first plane is written as two numbers, with as
/// many `slashes` between them as stand before the first.
fn numbered(after: &str, slashes: usize) -> Option<(char, usize)> {
    if let Some((digits, _)) = after
        .strip_prefix("u{")
        .and_then(|rest| rest.split_once('}'))
    {
        let one = char::from_u32(u32::from_str_radix(digits, 16).ok()?)?;
        return Some((one, "u{}".len() + digits.len()));
    }
    let digits = if after.starts_with('x') { 2 } else { 4 };
    let number = |text: &str| u16::from_str_radix(text.get(1..=digits)?, 16).ok();
    let first = number(after)?;
    let length = 1 + digits;
    if let Some(Ok(one)) = char::decode_utf16([first]).next() {
        return Some((one, length));
    }
    let second = after
        .get(length + slashes..)
        .filter(|rest| rest.starts_with('u'))
        .and_then(number)?;
    let one = char::decode_utf16([first, second]).next()?.ok()?;
    Some((one, length + slashes + length))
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
