//! Whether a text shows that an ordinary word in it is a name.

use std::ops::Range;

use super::escapes::{bare, said};
use super::words::{joins, Word};
use super::Kind;

/// What opens around a name, and what closes it.
const AROUND: [(char, char); 13] = [
    ('"', '"'),
    ('\'', '\''),
    ('`', '`'),
    ('‘', '’'),
    ('“', '”'),
    ('«', '»'),
    ('‹', '›'),
    ('「', '」'),
    ('『', '』'),
    ('《', '》'),
    ('(', ')'),
    ('[', ']'),
    ('<', '>'),
];

/// What a text calls the value after it, where that value is a name.
const LABELS: [&str; 33] = [
    "account",
    "album",
    "artist",
    "audiobook",
    "author",
    "book",
    "client",
    "device",
    "devicename",
    "displayname",
    "domain",
    "endpoint",
    "film",
    "guest",
    "host",
    "hostname",
    "login",
    "member",
    "movie",
    "name",
    "nickname",
    "owner",
    "phone",
    "profile",
    "series",
    "server",
    "show",
    "song",
    "title",
    "topic",
    "track",
    "user",
    "username",
];

/// The first year a title is marked with, and the year after the last.
const YEARS: Range<u16> = 1900..2100;

/// Whether what stands at `standing` in `text`, which reads as `written` without its marks
/// and could be ordinary words, is shown to be a name of `kind`, where `next` is the word
/// after it.
pub(super) fn as_a_name(
    kind: Kind,
    written: &str,
    text: &str,
    standing: &Range<usize>,
    next: Option<&Word>,
) -> bool {
    let (before, after) = around(text, standing);
    let (before, after) = (before.as_str(), after.as_str());
    let held = bare(text.get(standing.clone()).unwrap_or_default());
    enclosed(before, after)
        || labelled(before, &held)
        || written_as_one(written, &held)
        || match kind {
            Kind::Title => next.is_some_and(|next| dated(text, standing.end, next)),
            Kind::Address => linked(before, after),
            Kind::Member => at_home(before),
            Kind::Device | Kind::Endpoint => false,
        }
}

/// What stands before and after `standing` on its line of `text`, as it reads.
fn around(text: &str, standing: &Range<usize>) -> (String, String) {
    let before = text.get(..standing.start).unwrap_or_default();
    let after = text.get(standing.end..).unwrap_or_default();
    let line = before.rsplit('\n').next().unwrap_or_default();
    let rest = after.split('\n').next().unwrap_or_default();
    (said(line), said(rest))
}

/// Whether quotes or brackets stand on both sides.
fn enclosed(before: &str, after: &str) -> bool {
    let opened = before.chars().next_back();
    let closed = after.trim_start_matches('\\').chars().next();
    AROUND
        .iter()
        .any(|(opens, closes)| opened == Some(*opens) && closed == Some(*closes))
}

/// Whether a label stands before it, with a sign between them or, where what is `held`
/// begins with a capital, a space.
fn labelled(before: &str, held: &str) -> bool {
    let signed = before.trim_end_matches(' ').strip_suffix([':', '=']);
    let spaced = before
        .strip_suffix(' ')
        .filter(|_| held.starts_with(char::is_uppercase));
    signed.or(spaced).is_some_and(|label| {
        let label = label.trim_end_matches(['"', '\'']);
        label
            .rsplit(|one: char| !one.is_ascii_alphabetic())
            .next()
            .is_some_and(|word| LABELS.contains(&word.to_ascii_lowercase().as_str()))
    })
}

/// Whether what is `held` is several words joined as a name is and a sentence is not:
/// by a sign that is no space and no apostrophe, or each capital where the name has it.
fn written_as_one(written: &str, held: &str) -> bool {
    let several = held.contains(|one: char| !one.is_alphanumeric());
    let capitals = written
        .split(|one: char| !one.is_alphanumeric())
        .filter(|word| word.starts_with(char::is_uppercase))
        .count();
    let unspaced = held.contains(char::is_alphabetic) && !held.contains([' ', '-', '/']);
    let letters =
        |text: &str| -> String { text.chars().filter(|one| one.is_alphanumeric()).collect() };
    let joined = held.contains(|one: char| !one.is_alphanumeric() && !matches!(one, '\'' | '’'));
    (joined && unspaced) || (several && capitals > 1 && letters(held) == letters(written))
}

/// Whether the word after a title is its year, and not a date, or says which episode it is.
fn dated(text: &str, end: usize, next: &Word) -> bool {
    let after = text.get(next.to..).unwrap_or_default();
    let date = after
        .strip_prefix(['-', '/'])
        .is_some_and(|rest| rest.starts_with(|one: char| one.is_ascii_digit()));
    let year = next.text.len() == 4 && next.text.parse().is_ok_and(|year| YEARS.contains(&year));
    joins(text.get(end..next.from).unwrap_or_default()) && ((year && !date) || numbered(&next.text))
}

/// Whether `word` says which season or episode something is, as `s01`, `s01e02` and `1x02`
/// do.
fn numbered(word: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.chars().all(|one| one.is_ascii_digit());
    word.strip_prefix('s')
        .is_some_and(|rest| rest.split('e').all(digits))
        || word
            .split_once('x')
            .is_some_and(|(season, episode)| digits(season) && digits(episode))
        || matches!(word, "season" | "episode")
}

/// Whether what stands before it is the directory that holds everybody's home.
fn at_home(before: &str) -> bool {
    let slashes = ['/', '\\'];
    let above = before.trim_end_matches(slashes);
    above.len() < before.len() && above.rsplit(slashes).next().is_some_and(super::homes)
}

/// Whether an address stands in a link, after a login, before a port or before a path on it.
fn linked(before: &str, after: &str) -> bool {
    before.ends_with("//")
        || before.ends_with('@')
        || after
            .strip_prefix(':')
            .is_some_and(|on| on.starts_with(|one: char| one.is_ascii_digit() || one == '/'))
}
