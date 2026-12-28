//! Finding the media files a line of free text names, each whole.
//!
//! A title is in the name of the file and in the directories it sits in, and both hold
//! spaces, so a name is not a word. Where quotes or brackets enclose one, it is what they
//! enclose. Otherwise it runs from where a path starts, or from the last clear separator,
//! to its extension. Where a line leaves it open what is title and what is sentence, more is
//! taken rather than less.

use std::collections::BTreeSet;
use std::ops::Range;

/// What a file that carries a title is called at the end.
const EXTENSIONS: [&str; 32] = [
    "mkv", "mp4", "avi", "m4v", "mov", "webm", "wmv", "mpg", "mpeg", "m2ts", "iso", "srt", "ass",
    "ssa", "vtt", "nfo", "flac", "mp3", "m4a", "m4b", "ogg", "opus", "wav", "epub", "mobi", "azw3",
    "cbz", "cbr", "nzb", "torrent", "vob", "idx",
];

/// What encloses a name on both sides with the same mark.
const QUOTES: [char; 3] = ['"', '\'', '`'];

/// What encloses a name between two marks.
const BRACKETS: [(char, char); 2] = [('[', ']'), ('(', ')')];

/// What a name follows where nothing encloses it and no path starts.
const SEPARATORS: [&str; 6] = [": ", "| ", "> ", "=", "\"", "\t"];

/// A media file a line names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Named {
    /// Where in the line it stands, the directories before it included.
    pub(super) at: Range<usize>,
    /// The name of the file alone, which is the same wherever it stands.
    pub(super) file: String,
    /// Whether the line says for certain where the name begins.
    pub(super) certain: bool,
}

/// Every media file `line` names, in order, none overlapping another.
pub(super) fn named(line: &str) -> Vec<Named> {
    let mut found: Vec<Named> = Vec::new();
    for end in ends(line) {
        let after = found.last().map_or(0, |one| one.at.end);
        let Some(before) = line.get(after..end) else {
            continue;
        };
        let closing = line.get(end..).and_then(|rest| rest.chars().next());
        let enclosed = closing.and_then(|closing| enclosing(before, closing));
        let start = enclosed
            .or_else(|| path_start(before))
            .unwrap_or_else(|| separated(before));
        let Some(name) = before.get(start..) else {
            continue;
        };
        let lead = name.len() - name.trim_start().len();
        let name = name.trim_start();
        let last = name.rfind(['/', '\\']);
        let file = last
            .and_then(|at| name.get(at + 1..))
            .unwrap_or(name)
            .to_owned();
        found.push(Named {
            at: after + start + lead..end,
            file,
            certain: enclosed.is_some() || last.is_some(),
        });
    }
    found
}

/// The file among `known` that `file`, a name nobody can say the beginning of, ends with:
/// the longest, so one name is not taken for another it holds.
pub(super) fn known_as<'a>(known: &'a BTreeSet<String>, file: &str) -> Option<&'a String> {
    known
        .iter()
        .filter(|one| {
            file.strip_suffix(one.as_str())
                .is_some_and(|before| before.is_empty() || before.ends_with(char::is_whitespace))
        })
        .max_by_key(|one| one.len())
}

/// Where each media file's extension ends in `line`.
fn ends(line: &str) -> Vec<usize> {
    let lowered = line.to_ascii_lowercase();
    lowered
        .match_indices('.')
        .filter_map(|(dot, _)| {
            let bare = |before: char| before.is_whitespace() || "\"'`/\\[(*".contains(before);
            if lowered.get(..dot)?.chars().next_back().is_none_or(bare) {
                return None;
            }
            let rest = lowered.get(dot + 1..)?;
            let length = rest
                .find(|one: char| !one.is_alphanumeric())
                .unwrap_or(rest.len());
            EXTENSIONS
                .contains(&rest.get(..length)?)
                .then_some(dot + 1 + length)
        })
        .collect()
}

/// Where what `closing` closes begins in `before`, where something there opens it.
fn enclosing(before: &str, closing: char) -> Option<usize> {
    if QUOTES.contains(&closing) {
        return before
            .char_indices()
            .rfind(|(at, one)| *one == closing && starts_something(before, *at))
            .map(|(at, one)| at + one.len_utf8());
    }
    let (opens, closes) = BRACKETS.into_iter().find(|(_, one)| *one == closing)?;
    let mut depth = 1_usize;
    for (at, one) in before.char_indices().rev() {
        if one == closes {
            depth += 1;
        } else if one == opens {
            depth -= 1;
            if depth == 0 {
                return Some(at + one.len_utf8());
            }
        }
    }
    None
}

/// Where the first path in `text` begins: a root or a drive, where something can start.
fn path_start(text: &str) -> Option<usize> {
    text.char_indices()
        .find(|(at, one)| {
            let rest = text.get(at + one.len_utf8()..).unwrap_or_default();
            let rooted = *one == '/' || (*one == '\\' && rest.starts_with('\\'));
            let drive = one.is_ascii_alphabetic() && rest.starts_with(":\\");
            (rooted || drive) && starts_something(text, *at)
        })
        .map(|(at, _)| at)
}

/// Whether what stands at `at` in `text` is the beginning of something.
fn starts_something(text: &str, at: usize) -> bool {
    text.get(..at)
        .and_then(|before| before.chars().next_back())
        .is_none_or(|before| before.is_whitespace() || "\"'`=([{,<>:|".contains(before))
}

/// Where what follows the last separator in `text` begins.
fn separated(text: &str) -> usize {
    SEPARATORS
        .iter()
        .filter_map(|separator| text.rfind(separator).map(|at| at + separator.len()))
        .max()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
