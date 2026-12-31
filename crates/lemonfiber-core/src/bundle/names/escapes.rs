//! The characters a text stands for: an escape of a link, of a quoted text or of a page
//! read as what it names, and an instruction to a terminal as one.

use super::letters::{composed, marking, unmarked};

/// What begins an instruction to a terminal.
pub(super) const ESCAPE: char = '\u{1b}';

/// What begins the same instruction as one character.
const INTRODUCED: char = '\u{9b}';

/// The most a character's name takes in a page, with what ends it.
const NAMED_WITHIN: usize = 12;

/// The characters a page names, by the name it gives them.
const NAMED: [(&str, char); 21] = [
    ("AElig", 'Æ'),
    ("Oslash", 'Ø'),
    ("aelig", 'æ'),
    ("apos", '\''),
    ("bull", '•'),
    ("gt", '>'),
    ("hellip", '…'),
    ("laquo", '«'),
    ("ldquo", '“'),
    ("lsquo", '‘'),
    ("lt", '<'),
    ("mdash", '—'),
    ("middot", '·'),
    ("nbsp", '\u{a0}'),
    ("ndash", '–'),
    ("oslash", 'ø'),
    ("quot", '"'),
    ("raquo", '»'),
    ("rdquo", '”'),
    ("rsquo", '’'),
    ("szlig", 'ß'),
];

/// The marks a page names after the letter they are written on, by the name it gives them.
const MARKED: [(&str, char); 8] = [
    ("acute", '\u{301}'),
    ("caron", '\u{30c}'),
    ("cedil", '\u{327}'),
    ("circ", '\u{302}'),
    ("grave", '\u{300}'),
    ("ring", '\u{30a}'),
    ("tilde", '\u{303}'),
    ("uml", '\u{308}'),
];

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

/// `text` as it reads, without the marks written on its letters.
pub(super) fn bare(text: &str) -> String {
    let mut bare = String::with_capacity(text.len());
    for one in said(text).chars().filter(|one| !marking(*one)) {
        unmarked(one, &mut bare);
    }
    bare
}

/// The character `text` holds at `from`, an escape read as what it stands for and a colour
/// as [`ESCAPE`], and how many bytes it takes.
pub(super) fn next(text: &str, from: usize, reading: Reading) -> Option<(char, usize)> {
    let rest = text.get(from..)?;
    let one = rest.chars().next()?;
    let whole = match one {
        '%' => escaped(rest),
        '&' => entity(rest),
        '\\' if reading != Reading::Literal => quoted(rest),
        _ => None,
    };
    let (one, length) = whole.unwrap_or((one, one.len_utf8()));
    let after = rest.get(length..).unwrap_or_default();
    Some(match one {
        INTRODUCED => (ESCAPE, length + instructed(after)),
        ESCAPE => (ESCAPE, length + instruction(after)),
        _ => (one, length),
    })
}

/// How many bytes after an escape say what a terminal is to do: a colour, the letters it
/// writes with, or a setting of one digit or sign.
fn instruction(after: &str) -> usize {
    let bytes = after.as_bytes();
    match bytes.first() {
        Some(b'[') => 1 + instructed(after.get(1..).unwrap_or_default()),
        Some(b'!'..=b'/') => {
            let between = bytes
                .iter()
                .take_while(|one| (b'!'..=b'/').contains(*one))
                .count();
            let ends = bytes
                .get(between)
                .is_some_and(|one| (b'0'..=b'~').contains(one));
            between + usize::from(ends)
        }
        Some(b'0'..=b'?') => 1,
        _ => 0,
    }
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

/// The character a page writes as what stands at the start of `rest`, and how many bytes
/// that takes: `&eacute;`, `&#233;` or `&#xe9;`, its `&` written as `&amp;` any number of
/// times over.
fn entity(rest: &str) -> Option<(char, usize)> {
    let after = rest.strip_prefix('&')?;
    let told = after.trim_start_matches("amp;");
    let again = after.len() - told.len();
    match named(told) {
        Some((one, length)) => Some((one, 1 + again + length)),
        None => (again > 0).then_some(('&', 1 + again)),
    }
}

/// The character `told` names up to its first `;`, and how many bytes that takes.
fn named(told: &str) -> Option<(char, usize)> {
    let ends = told
        .bytes()
        .take(NAMED_WITHIN)
        .position(|one| one == b';')?;
    let name = told.get(..ends)?;
    let one = match name.strip_prefix('#') {
        Some(number) => {
            let (digits, radix) = number
                .strip_prefix(['x', 'X'])
                .map_or((number, 10), |digits| (digits, 16));
            char::from_u32(u32::from_str_radix(digits, radix).ok()?)?
        }
        None => lettered(name)?,
    };
    Some((one, ends + 1))
}

/// The character a page calls `name`.
fn lettered(name: &str) -> Option<char> {
    if let Some((_, one)) = NAMED.iter().find(|(known, _)| *known == name) {
        return Some(*one);
    }
    let mut letters = name.chars();
    let letter = letters.next()?;
    let (_, mark) = MARKED
        .iter()
        .find(|(known, _)| *known == letters.as_str())?;
    composed(letter, *mark)
}
