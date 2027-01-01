//! An exporter's page read in the Prometheus text format: each sample with its labels and
//! value, and the type each family declares, so a counter is told from a gauge.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::is_series_name;

use lunarlight_promql::{Labels, NAME};

/// What a family declares itself to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Only ever rises, falling back to zero where its exporter restarts.
    Counter,
    /// Rises and falls.
    Gauge,
    /// Buckets, a sum and a count.
    Histogram,
    /// Quantiles, a sum and a count.
    Summary,
    /// Declares nothing of itself.
    Untyped,
}

impl Kind {
    /// The kind `word` declares, where it is one.
    fn of(word: &str) -> Option<Self> {
        match word {
            "counter" => Some(Self::Counter),
            "gauge" => Some(Self::Gauge),
            "histogram" => Some(Self::Histogram),
            "summary" => Some(Self::Summary),
            "untyped" => Some(Self::Untyped),
            _ => None,
        }
    }
}

/// One sample a page holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Its series, its name among its labels.
    pub labels: Labels,
    /// Its value.
    pub value: f64,
    /// When the exporter says it was taken, in milliseconds since the epoch, where it says.
    pub at_ms: Option<i64>,
}

/// A page read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    /// Each sample, in the order the page holds it, a series held twice kept once.
    pub samples: Vec<Sample>,
    /// The kind each family declares, by its name.
    pub kinds: BTreeMap<String, Kind>,
    /// How many samples repeated a series already held, and were dropped.
    pub repeated: usize,
}

/// Why a page could not be read, as Prometheus refuses the whole of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// The line it stopped at, from 1.
    pub line: usize,
    /// What is wrong with it.
    pub why: String,
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.why)
    }
}

/// Whether `name` is a label name: a letter or `_` first, then letters, digits and `_`.
#[must_use]
pub fn is_label_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|rest| rest.is_ascii_alphanumeric() || rest == '_')
}

/// The kind of the family a sample named `name` belongs to, where its page declares one:
/// its own name's, or for a histogram's or summary's part, the family it is part of.
#[must_use]
pub fn kind_of(kinds: &BTreeMap<String, Kind>, name: &str) -> Kind {
    if let Some(kind) = kinds.get(name) {
        return *kind;
    }
    ["_bucket", "_sum", "_count"]
        .iter()
        .filter_map(|suffix| name.strip_suffix(suffix))
        .find_map(|family| {
            kinds
                .get(family)
                .filter(|kind| matches!(kind, Kind::Histogram | Kind::Summary))
        })
        .copied()
        .unwrap_or(Kind::Untyped)
}

/// `page` read.
///
/// # Errors
///
/// The first line that is neither a comment, a blank, nor a sample written as the format
/// writes one.
pub fn read(page: &str) -> Result<Page, Unreadable> {
    let mut read = Page::default();
    let mut held = std::collections::BTreeSet::new();
    for (index, line) in page.lines().enumerate() {
        let at = |why: String| Unreadable {
            line: index + 1,
            why,
        };
        let line = line.trim_matches([' ', '\t', '\r']);
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            typed(comment, &mut read.kinds).map_err(at)?;
            continue;
        }
        let sample = sampled(line).map_err(at)?;
        if held.insert(sample.labels.clone()) {
            read.samples.push(sample);
        } else {
            read.repeated += 1;
        }
    }
    Ok(read)
}

/// The kind a `# TYPE` comment declares, kept; any other comment, passed over.
fn typed(comment: &str, kinds: &mut BTreeMap<String, Kind>) -> Result<(), String> {
    let mut words = comment.split_ascii_whitespace();
    if words.next() != Some("TYPE") {
        return Ok(());
    }
    let (Some(name), Some(word), None) = (words.next(), words.next(), words.next()) else {
        return Err("a type comment names a family and one kind".to_owned());
    };
    if !is_series_name(name) {
        return Err(format!("{name} is no family name"));
    }
    let kind = Kind::of(word).ok_or_else(|| format!("{word} is no kind a family is"))?;
    if kinds.insert(name.to_owned(), kind).is_some() {
        return Err(format!("{name} is typed twice"));
    }
    Ok(())
}

/// One sample line read: its name, its labels, its value and its timestamp.
fn sampled(line: &str) -> Result<Sample, String> {
    let named = line.find(['{', ' ', '\t']).unwrap_or(line.len());
    let (name, mut rest) = line.split_at(named);
    if !is_series_name(name) {
        return Err(format!("{name} is no series name"));
    }
    let mut labels = BTreeMap::from([(NAME.to_owned(), name.to_owned())]);
    if let Some(inner) = rest.strip_prefix('{') {
        rest = labelled(inner, &mut labels)?;
    }
    let mut words = rest.split_ascii_whitespace();
    let value = words
        .next()
        .ok_or_else(|| format!("{name} has no value"))
        .and_then(valued)?;
    let at_ms = words
        .next()
        .map(|stamp| {
            stamp
                .parse::<i64>()
                .map_err(|_| format!("{stamp} is no timestamp in milliseconds"))
        })
        .transpose()?;
    if let Some(extra) = words.next() {
        return Err(format!("{extra} follows the timestamp"));
    }
    Ok(Sample {
        labels: Labels::new(labels),
        value,
        at_ms,
    })
}

/// A value as the format writes one: a number, `NaN`, or an infinity signed or not, in any
/// case.
fn valued(word: &str) -> Result<f64, String> {
    word.parse::<f64>()
        .map_err(|_| format!("{word} is no value"))
}

/// The labels between braces read into `labels`, and what follows the closing brace.
fn labelled<'a>(
    mut inner: &'a str,
    labels: &mut BTreeMap<String, String>,
) -> Result<&'a str, String> {
    loop {
        inner = inner.trim_start_matches([' ', '\t']);
        if let Some(after) = inner.strip_prefix('}') {
            return Ok(after);
        }
        let equals = inner
            .find('=')
            .ok_or_else(|| "a label is written name=\"value\"".to_owned())?;
        let name = inner[..equals].trim_end_matches([' ', '\t']);
        if !is_label_name(name) || name == NAME {
            return Err(format!("{name} is no label name"));
        }
        let quoted = inner[equals + 1..]
            .trim_start_matches([' ', '\t'])
            .strip_prefix('"')
            .ok_or_else(|| format!("{name}'s value is not quoted"))?;
        let (value, after) =
            unquoted(quoted).ok_or_else(|| format!("{name}'s value is not closed"))?;
        if labels.insert(name.to_owned(), value).is_some() {
            return Err(format!("{name} is labelled twice"));
        }
        inner = after.trim_start_matches([' ', '\t']);
        if let Some(next) = inner.strip_prefix(',') {
            inner = next;
        } else if !inner.starts_with('}') {
            return Err("labels are separated by commas and closed by a brace".to_owned());
        }
    }
}

/// A quoted value up to its closing quote, its escapes read, and what follows the quote.
fn unquoted(quoted: &str) -> Option<(String, &str)> {
    let mut value = String::new();
    let mut chars = quoted.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((value, quoted.get(at + 1..)?)),
            '\\' => match chars.next()?.1 {
                'n' => value.push('\n'),
                escaped @ ('\\' | '"') => value.push(escaped),
                other => {
                    value.push('\\');
                    value.push(other);
                }
            },
            _ => value.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests;
