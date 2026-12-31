//! What a character of a name reads as, whatever mark is written on it and however it is
//! built up of others.

use icu_normalizer::properties::{
    CanonicalCombiningClassMapBorrowed, CanonicalCompositionBorrowed,
    CanonicalDecompositionBorrowed, Decomposed,
};

/// Each letter that is another with something drawn through it, two written as one, or
/// another shape of one that has two small ones, by what it reads as.
const FOLDED: [(&str, &str); 13] = [
    ("ae", "æ"),
    ("d", "đð"),
    ("h", "ħ"),
    ("i", "ı"),
    ("l", "łŀ"),
    ("n", "ŉ"),
    ("o", "ø"),
    ("oe", "œ"),
    ("s", "ſ"),
    ("ss", "ß"),
    ("t", "ŧ"),
    ("th", "þ"),
    ("σ", "ς"),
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

/// The characters that are not seen: what joins or parts the letters beside it, says which
/// way a text runs, or says how the character before it is drawn.
const UNSEEN: [(char, char); 11] = [
    ('\u{ad}', '\u{ad}'),
    ('\u{34f}', '\u{34f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{180b}', '\u{180f}'),
    ('\u{200c}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{20dd}', '\u{20e4}'),
    ('\u{fe00}', '\u{fe0f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{e0000}', '\u{e0fff}'),
];

/// Whether `one` is in one of `ranges`.
pub(super) fn within(ranges: &[(char, char)], one: char) -> bool {
    ranges
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&one))
}

/// Whether `one` is a character of a script whose words have no boundary to look for.
pub(super) fn unspaced(one: char) -> bool {
    !one.is_ascii() && within(&UNSPACED, one)
}

/// Whether `one` belongs to the letter before it: a mark written on it, or a character that
/// is not seen.
pub(super) fn marking(one: char) -> bool {
    !one.is_ascii()
        && (CanonicalCombiningClassMapBorrowed::new().get_u8(one) != 0 || within(&UNSEEN, one))
}

/// The one character that `first` and `second` after it are written as.
pub(super) fn composed(first: char, second: char) -> Option<char> {
    CanonicalCompositionBorrowed::new().compose(first, second)
}

/// Add `one` to `bare` without the marks written on it.
pub(super) fn unmarked(one: char, bare: &mut String) {
    if one.is_ascii() {
        bare.push(one);
        return;
    }
    match CanonicalDecompositionBorrowed::new().decompose(one) {
        Decomposed::Default if marking(one) => {}
        Decomposed::Default => bare.push(one),
        Decomposed::Singleton(one) => unmarked(one, bare),
        Decomposed::Expansion(first, second) => {
            unmarked(first, bare);
            unmarked(second, bare);
        }
    }
}

/// Add `one` to `spelled` without its case or its marks.
pub(super) fn folded(one: char, spelled: &mut String) {
    if one.is_ascii() {
        spelled.push(one.to_ascii_lowercase());
        return;
    }
    let mut bare = String::new();
    for low in one.to_lowercase() {
        unmarked(low, &mut bare);
    }
    for low in bare.chars() {
        match FOLDED.iter().find(|(_, written)| written.contains(low)) {
            Some((plain, _)) => spelled.push_str(plain),
            None => spelled.push(low),
        }
    }
}
