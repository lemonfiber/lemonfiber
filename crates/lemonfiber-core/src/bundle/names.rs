//! Replacing the names, titles and addresses lemonfiber knows in text that names no fields.
//!
//! Each becomes a stand-in of its kind and a number, `<member-1>` or `<title-4>`, the same
//! one wherever the value stands in one bundle. A value is found by its words, whatever
//! their case and whatever joins them, the longest first.
//!
//! A name can also be an ordinary word. One made only of [`ORDINARY`] words or digits, or
//! of too few letters, is replaced only where the text shows it is a name: see [`shown`].

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};

mod shown;
mod words;

use super::Filenames;
use words::{joins, unspaced, words, Reading, Word};

/// The words logs and sentences are written with, one a line.
const ORDINARY: &str = include_str!("names/ordinary.txt");

/// The fewest letters a value holds that is replaced wherever it stands.
const LETTERS: usize = 4;

/// How many letters a character counts for in a script written without spaces.
const UNSPACED_LETTERS: usize = 2;

/// What a known value is, in the order that settles one that is several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    /// Its words.
    words: Vec<String>,
    /// How it is written.
    written: String,
    /// Whether it could be read as ordinary words, so that it is replaced only where the
    /// text shows it is a name.
    plain: bool,
}

/// The numbers given out so far.
#[derive(Debug, Default)]
struct Numbers {
    /// The number of each value met, by its words.
    given: HashMap<String, usize>,
    /// How many of each kind were met.
    met: BTreeMap<Kind, usize>,
}

/// The values that begin with one word.
#[derive(Debug, Default)]
struct Beginning {
    /// Those of more words, by their second, the longest first.
    longer: HashMap<String, Vec<Known>>,
    /// The one that is that word alone.
    alone: Option<Known>,
}

/// The values lemonfiber knows, and the numbers they were given in one bundle.
#[derive(Debug, Default)]
pub(crate) struct Names {
    /// The values that begin with each word.
    known: HashMap<String, Beginning>,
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
        let mut spelled: BTreeMap<String, Known> = BTreeMap::new();
        let mut sorted: Vec<&(Kind, String)> = values.iter().collect();
        sorted.sort();
        for (kind, written) in sorted {
            let written = written.trim();
            let key = spelling(&without_apostrophes(written));
            for form in [spelling(written), key.clone()] {
                if form.is_empty() {
                    continue;
                }
                spelled.entry(form.join(" ")).or_insert_with(|| Known {
                    kind: *kind,
                    key: key.join(" "),
                    plain: !(*kind == Kind::Address && located(written)) && plain(&form, &ordinary),
                    words: form,
                    written: written.to_owned(),
                });
            }
        }
        let mut longest: Vec<Known> = spelled.into_values().collect();
        longest.sort_by_key(|one| std::cmp::Reverse(one.words.len()));
        let mut names = Self::default();
        for one in longest {
            let mut words = one.words.iter().cloned();
            let beginning = names
                .known
                .entry(words.next().unwrap_or_default())
                .or_default();
            match words.next() {
                Some(second) => beginning.longer.entry(second).or_default().push(one),
                None => beginning.alone = Some(one),
            }
        }
        names
    }

    /// `text` with each value it holds replaced by its stand-in; titles stay where
    /// `filenames` are shown, since a filename holds its title. A text that can be read more
    /// than one way loses what any of them holds.
    pub(crate) fn replaced(&self, text: &str, filenames: Filenames) -> String {
        if self.known.is_empty() {
            return text.to_owned();
        }
        Reading::of(text).fold(text.to_owned(), |text, reading| {
            self.replaced_reading(&text, filenames, reading)
        })
    }

    /// `text`, read as `reading` says, with each value it holds replaced by its stand-in.
    fn replaced_reading(&self, text: &str, filenames: Filenames, reading: Reading) -> String {
        let words = words(text, reading);
        let mut said = String::with_capacity(text.len());
        let (mut from, mut at) = (0, 0);
        while let Some(rest) = words.get(at..).filter(|rest| !rest.is_empty()) {
            let Some((one, standing)) = self.longest(text, rest) else {
                at += 1;
                continue;
            };
            at += one.words.len();
            if one.kind == Kind::Title && filenames == Filenames::Shown {
                continue;
            }
            said.push_str(text.get(from..standing.start).unwrap_or_default());
            said.push_str(&self.stand_in(one));
            from = standing.end;
        }
        said.push_str(text.get(from..).unwrap_or_default());
        said
    }

    /// The longest value `rest` of the words of `text` begins with, and where it stands.
    fn longest(&self, text: &str, rest: &[Word]) -> Option<(&Known, std::ops::Range<usize>)> {
        let mut words = rest.iter().map(|word| word.text.as_str());
        let beginning = self.known.get(words.next()?)?;
        let longer = words.next().and_then(|second| beginning.longer.get(second));
        longer
            .into_iter()
            .flatten()
            .chain(&beginning.alone)
            .find_map(|one| Some((one, stands(one, text, rest)?)))
    }

    /// What `one` is shown as instead of itself.
    fn stand_in(&self, one: &Known) -> String {
        let mut numbers = self.numbers.lock().unwrap_or_else(PoisonError::into_inner);
        let Numbers { given, met } = &mut *numbers;
        let number = given.entry(one.key.clone()).or_insert_with(|| {
            let met = met.entry(one.kind).or_default();
            *met += 1;
            *met
        });
        format!("<{}-{number}>", one.kind.word())
    }
}

/// Where `one` stands in `text`, where `rest` of its words begin with it.
fn stands(one: &Known, text: &str, rest: &[Word]) -> Option<std::ops::Range<usize>> {
    let here = rest.get(..one.words.len())?;
    if !here.iter().map(|word| &word.text).eq(&one.words) {
        return None;
    }
    let standing = here.first()?.from..here.last()?.to;
    let held = text.get(standing.clone())?;
    let next = rest.get(one.words.len());
    let joined = here
        .iter()
        .zip(here.iter().skip(1))
        .all(|(before, after)| joins(text.get(before.to..after.from).unwrap_or_default()));
    let exact = one.kind != Kind::Address || words::said(held).eq_ignore_ascii_case(&one.written);
    let named = !one.plain || shown::as_a_name(one.kind, &one.written, text, &standing, next);
    (joined && exact && named).then_some(standing)
}

/// The words of `written`.
fn spelling(written: &str) -> Vec<String> {
    words(written, Reading::Literal)
        .into_iter()
        .map(|word| word.text)
        .collect()
}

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

#[cfg(test)]
mod tests;
