//! How a file system compares a name.

/// The marks some file systems leave out of a name they compare.
const UNSEEN: [std::ops::RangeInclusive<char>; 4] = [
    '\u{200c}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{206a}'..='\u{206f}',
    '\u{feff}'..='\u{feff}',
];

/// `name` as a file system that takes several spellings for one name compares it: without
/// regard to case, without the marks some leave out, and without what Windows drops at its end.
pub(super) fn folded(name: &str) -> String {
    let name = name.split(':').next().unwrap_or_default();
    name.trim_end_matches(['.', ' '])
        .chars()
        .filter(|one| !UNSEEN.iter().any(|unseen| unseen.contains(one)))
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect()
}
