//! Replacing the names, titles and addresses lemonfiber knows in text that names no fields.
//!
//! Each becomes a stand-in of its kind and a number, `<member-1>` or `<title-4>`, the same
//! one wherever the value stands in one bundle. A value is found by its words, whatever
//! their case and whatever joins them, the longest first, and by what stands between its
//! words where that is what stands between them as it is known.
//!
//! A name can also be an ordinary word. One made only of [`ORDINARY`] words or digits, or
//! of too few letters, is replaced only where the text shows it is a name: see [`shown`],
//! and where it holds a sign that no ordinary word does, wherever it stands as it is known.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::IpAddr;
use std::ops::Range;
use std::sync::{Mutex, PoisonError};

mod escapes;
mod letters;
mod shown;
mod words;

use super::Filenames;
use escapes::{bare, next, Reading, ESCAPE};
use letters::{marking, unspaced, within};
use words::{between_as, joins, words, Word};

/// The words logs and sentences are written with, one a line.
const ORDINARY: &str = include_str!("names/ordinary.txt");

/// The fewest letters a value holds that is replaced wherever it stands.
const LETTERS: usize = 4;

/// How many letters a character counts for in a script written without spaces.
const UNSPACED_LETTERS: usize = 2;

/// The signs a text is written with, outside ASCII. A value of these alone is replaced only
/// where the text shows it is a name.
const PUNCTUATION: [(char, char); 3] = [
    ('\u{a0}', '\u{bf}'),
    ('\u{2000}', '\u{206f}'),
    ('\u{3000}', '\u{303f}'),
];

/// What a known value is, in the order that settles one that is several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Kind {
    /// Somebody of the household.
    Member,
    /// A phone, a browser or a program let in.
    Device,
    /// Somewhere alerts are delivered.
    Endpoint,
    /// Where the household reaches this machine.
    Address,
    /// Something to watch, hear or read, or who made it.
    Title,
}

impl Kind {
    /// What a stand-in of this kind says it stands for.
    const fn word(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Device => "device",
            Self::Endpoint => "endpoint",
            Self::Address => "address",
            Self::Title => "title",
        }
    }

    /// Every value of this kind, as a sentence names them.
    pub(crate) const fn every(self) -> &'static str {
        match self {
            Self::Member => "names of members",
            Self::Device => "names of devices",
            Self::Endpoint => "names of alert endpoints",
            Self::Address => "addresses",
            Self::Title => "titles",
        }
    }
}

/// One spelling of a known value.
#[derive(Debug)]
struct Known {
    /// What it is.
    kind: Kind,
    /// What it is numbered by: its words, the same however it was written.
    key: String,
    /// Its words, none where it is made of signs alone.
    words: Vec<String>,
    /// What stands between each two of its words.
    between: Vec<String>,
    /// How it is written from its first word to its last, without the marks on its letters.
    written: String,
    /// What is written before its first word and after its last.
    around: (String, String),
    /// Whether it could be read as ordinary words, so that it is replaced only where the
    /// text shows it is a name.
    plain: bool,
    /// Whether it holds a sign, which tells it from ordinary words where it stands as it is
    /// known.
    signed: bool,
}

impl Known {
    /// The value of `kind` spelled `form` and numbered by `key`, where a word of `ordinary`
    /// is none of a name.
    fn spelled(kind: Kind, form: &str, key: String, ordinary: &BTreeSet<&str>) -> Self {
        let found = words(form, Reading::Literal);
        let core = match (found.first(), found.last()) {
            (Some(first), Some(last)) => first.from..last.to,
            _ => 0..form.len(),
        };
        let part = |range: Range<usize>| form.get(range).unwrap_or_default();
        let between: Vec<String> = found
            .iter()
            .zip(found.iter().skip(1))
            .map(|(before, after)| part(before.to..after.from).to_owned())
            .collect();
        let written = bare(part(core.clone()));
        let around = (
            part(0..core.start).to_owned(),
            part(core.end..form.len()).to_owned(),
        );
        let words: Vec<String> = found.into_iter().map(|word| word.text).collect();
        let plain = if words.is_empty() {
            written
                .chars()
                .all(|one| one.is_ascii() || within(&PUNCTUATION, one))
        } else {
            !(kind == Kind::Address && located(form))
                && (plain(&words, ordinary) || contracted(&words, &between, ordinary))
        };
        Self {
            kind,
            key,
            words,
            between,
            written,
            around,
            plain,
            signed: form
                .chars()
                .any(|one| !(one.is_alphanumeric() || one == ' ' || marking(one))),
        }
    }

    /// Where it stands in `text`, where `rest` of its words begin with it.
    fn standing(&self, text: &str, rest: &[Word]) -> Option<Standing<'_>> {
        let here = rest.get(..self.words.len())?;
        if !here.iter().map(|word| &word.text).eq(&self.words) {
            return None;
        }
        let core = here.first()?.from..here.last()?.to;
        let joined = here
            .iter()
            .zip(here.iter().skip(1))
            .map(|(before, after)| text.get(before.to..after.from).unwrap_or_default())
            .zip(&self.between)
            .all(|(between, written)| joins(between) || between_as(between, written));
        let held = bare(text.get(core.clone())?);
        let alike = held.to_lowercase() == self.written.to_lowercase();
        let whole = self.whole(text, &core);
        let named = !self.plain
            || (self.signed && held == self.written && whole.is_some())
            || shown::as_a_name(
                self.kind,
                &self.written,
                text,
                &core,
                rest.get(self.words.len()),
            );
        (joined && named && (alike || self.kind != Kind::Address)).then(|| Standing {
            one: self,
            whole: whole.unwrap_or_else(|| core.clone()),
            core,
        })
    }

    /// `core` with what is written around it, where `text` holds that too.
    fn whole(&self, text: &str, core: &Range<usize>) -> Option<Range<usize>> {
        let (before, after) = &self.around;
        let held = text.get(..core.start)?.ends_with(before.as_str())
            && text.get(core.end..)?.starts_with(after.as_str());
        held.then(|| core.start - before.len()..core.end + after.len())
    }

    /// Everywhere it stands in `text`, where it is made of signs alone.
    fn drawn<'a>(&'a self, text: &str) -> Vec<Standing<'a>> {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some((_, length)) = next(text, from, Reading::Quoted) {
            let core = drawn_to(text, from, &self.written)
                .map(|to| from..to)
                .filter(|core| {
                    !self.plain || shown::as_a_name(self.kind, &self.written, text, core, None)
                });
            from = core.as_ref().map_or(from + length, |core| core.end);
            found.extend(core.map(|core| Standing {
                one: self,
                whole: core.clone(),
                core,
            }));
        }
        found
    }
}

/// Where the signs `written` end in `text`, where it holds them from `from` on.
fn drawn_to(text: &str, from: usize, written: &str) -> Option<usize> {
    let mut signs = written.chars().peekable();
    let mut at = from;
    while let Some(sign) = signs.peek() {
        let (one, length) = next(text, at, Reading::Quoted)?;
        at += length;
        if one == ESCAPE || marking(one) {
            continue;
        }
        if one != *sign {
            return None;
        }
        signs.next();
    }
    Some(at)
}

/// A known value where a text holds it.
#[derive(Debug)]
struct Standing<'a> {
    /// The value.
    one: &'a Known,
    /// From its first word to its last.
    core: Range<usize>,
    /// The same, with what is written around it where the text holds that.
    whole: Range<usize>,
}

/// The numbers given out so far.
#[derive(Debug, Default)]
struct Numbers {
    /// The number of each value met, by what it is and its words.
    given: HashMap<(Kind, String), usize>,
    /// How many of each kind were met.
    met: BTreeMap<Kind, usize>,
}

/// The values that begin with one word.
#[derive(Debug, Default)]
struct Beginning {
    /// Those of more words, by their second, the longest first.
    longer: HashMap<String, Vec<Known>>,
    /// Those that are that word alone.
    alone: Vec<Known>,
}

/// The values lemonfiber knows, and the numbers they were given in one bundle.
#[derive(Debug, Default)]
pub(crate) struct Names {
    /// The values that begin with each word.
    known: HashMap<String, Beginning>,
    /// The values made of signs alone.
    drawn: Vec<Known>,
    numbers: Mutex<Numbers>,
}

impl Names {
    /// The names among `values`, where a word in `ours` is as ordinary as one of
    /// [`ORDINARY`].
    pub(crate) fn of(values: &[(Kind, String)], ours: &[String]) -> Self {
        let ours: Vec<Word> = ours
            .iter()
            .flat_map(|one| words(one, Reading::Literal))
            .collect();
        let ordinary: BTreeSet<&str> = ORDINARY
            .lines()
            .chain(ours.iter().map(|word| word.text.as_str()))
            .collect();
        let mut spelled: BTreeMap<(Vec<String>, Kind, String), Known> = BTreeMap::new();
        for (kind, written) in values {
            let written = written.trim();
            let key = numbered_by(&without_apostrophes(written));
            for form in [
                written.to_owned(),
                without_apostrophes(written),
                written.replace(UNJOINED, " "),
            ] {
                let known = Known::spelled(*kind, &form, key.clone(), &ordinary);
                if !(known.words.is_empty() && known.written.is_empty()) {
                    spelled.insert((known.words.clone(), *kind, form), known);
                }
            }
        }
        let mut longest: Vec<Known> = spelled.into_values().collect();
        longest.sort_by_key(|one| Reverse(one.words.len()));
        let mut names = Self::default();
        for one in longest {
            let mut words = one.words.iter().cloned();
            let Some(first) = words.next() else {
                names.drawn.push(one);
                continue;
            };
            let beginning = names.known.entry(first).or_default();
            match words.next() {
                Some(second) => beginning.longer.entry(second).or_default().push(one),
                None => beginning.alone.push(one),
            }
        }
        names
    }

    /// `text` with each value it holds replaced by its stand-in; titles stay where
    /// `filenames` are shown, since a filename holds its title. A text that can be read more
    /// than one way loses what any of them holds.
    pub(crate) fn replaced(&self, text: &str, filenames: Filenames) -> String {
        let mut said = String::with_capacity(text.len());
        let mut from = 0;
        for Standing { one, whole, .. } in self.standing(text).into_values() {
            if one.kind == Kind::Title && filenames == Filenames::Shown {
                continue;
            }
            said.push_str(text.get(from..whole.start).unwrap_or_default());
            said.push_str(&self.stand_in(one));
            from = whole.end.max(from);
        }
        said.push_str(text.get(from..).unwrap_or_default());
        said
    }

    /// Each value `text` holds, by where its first word stands: the one of most words where
    /// two stand in one place, and of those the one of the first reading.
    fn standing(&self, text: &str) -> BTreeMap<usize, Standing<'_>> {
        let read = Reading::of(text).flat_map(|reading| self.read(text, reading));
        let drawn = self.drawn.iter().flat_map(|one| one.drawn(text));
        let mut every: Vec<Standing<'_>> = read.chain(drawn).collect();
        every.sort_by_key(|found| Reverse(found.one.words.len()));
        let mut standing: BTreeMap<usize, Standing<'_>> = BTreeMap::new();
        for found in every {
            let before = standing.range(..found.core.end).next_back();
            if before.is_none_or(|(_, before)| before.core.end <= found.core.start) {
                standing.insert(found.core.start, found);
            }
        }
        standing
    }

    /// Each value `text` holds, read as `reading` says.
    fn read(&self, text: &str, reading: Reading) -> Vec<Standing<'_>> {
        let words = words(text, reading);
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(rest) = words.get(at..).filter(|rest| !rest.is_empty()) {
            let longest = self.longest(text, rest);
            at += longest.as_ref().map_or(1, |found| found.one.words.len());
            found.extend(longest);
        }
        found
    }

    /// The longest value `rest` of the words of `text` begins with, and where it stands.
    fn longest(&self, text: &str, rest: &[Word]) -> Option<Standing<'_>> {
        let mut words = rest.iter().map(|word| word.text.as_str());
        let beginning = self.known.get(words.next()?)?;
        let longer = words.next().and_then(|second| beginning.longer.get(second));
        longer
            .into_iter()
            .flatten()
            .chain(&beginning.alone)
            .find_map(|one| one.standing(text, rest))
    }

    /// What `one` is shown as instead of itself.
    fn stand_in(&self, one: &Known) -> String {
        let mut numbers = self.numbers.lock().unwrap_or_else(PoisonError::into_inner);
        let Numbers { given, met } = &mut *numbers;
        let number = given.entry((one.kind, one.key.clone())).or_insert_with(|| {
            let met = met.entry(one.kind).or_default();
            *met += 1;
            *met
        });
        format!("<{}-{number}>", one.kind.word())
    }
}

/// What `written` is numbered by: its words, or its signs where it has none.
fn numbered_by(written: &str) -> String {
    let words: Vec<String> = words(written, Reading::Literal)
        .into_iter()
        .map(|word| word.text)
        .collect();
    if words.is_empty() {
        bare(written)
    } else {
        words.join(" ")
    }
}

/// What keeps two letters of one word from being joined, as Persian writes it. A text without
/// it has a space there.
const UNJOINED: char = '\u{200c}';

/// `written` as a release name writes it, which leaves an apostrophe out.
fn without_apostrophes(written: &str) -> String {
    written.replace(['\'', '’'], "")
}

/// What the directories that hold everybody's home are called.
const HOMES: [&str; 2] = ["home", "users"];

/// Whose home directory `place` lies in, by what that directory is called.
pub(crate) fn housed(place: &str) -> Option<String> {
    let mut parts = place.split(['/', '\\']).filter(|part| !part.is_empty());
    parts.by_ref().find(|part| homes(part))?;
    parts.next().map(str::to_owned)
}

/// Whether `directory` is one that holds everybody's home.
fn homes(directory: &str) -> bool {
    HOMES
        .iter()
        .any(|home| directory.eq_ignore_ascii_case(home))
}

/// Whether `written` can only be an address: one of numbers, or one holding a dot.
fn located(written: &str) -> bool {
    written.parse::<IpAddr>().is_ok() || written.contains('.')
}

/// Whether a value of these `words` could be read as ordinary words.
fn plain(words: &[String], ordinary: &BTreeSet<&str>) -> bool {
    let letters: usize = words
        .iter()
        .flat_map(|word| word.chars())
        .filter(|one| one.is_alphabetic() || unspaced(*one))
        .map(|one| if unspaced(one) { UNSPACED_LETTERS } else { 1 })
        .sum();
    letters < LETTERS
        || words.iter().all(|word| {
            ordinary.contains(word.as_str()) || word.chars().all(|one| one.is_ascii_digit())
        })
}

/// What a word is shortened to after an apostrophe, as in `it's` and `you'll`, but for the `t`
/// of `don't`, which follows nothing else.
const SHORTENED: [&str; 6] = ["d", "ll", "m", "re", "s", "ve"];

/// Whether these `words`, with what stands `between` them, are one word a sentence shortens.
fn contracted(words: &[String], between: &[String], ordinary: &BTreeSet<&str>) -> bool {
    let ([whole, rest], [joint]) = (words, between) else {
        return false;
    };
    matches!(joint.as_str(), "'" | "’")
        && (rest == "t"
            || (SHORTENED.contains(&rest.as_str()) && ordinary.contains(whole.as_str())))
}

#[cfg(test)]
mod tests;
