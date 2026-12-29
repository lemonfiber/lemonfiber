//! What the store holds, read as Prometheus' `/api/v1/labels`, `/api/v1/label/<name>/values`
//! and `/api/v1/series` read it: the series the selectors `match[]` gives select over a
//! range, each parameter read in the order Prometheus reads it.

use std::collections::BTreeSet;

use promql_parser::parser::VectorSelector;

use super::super::binary::go_quote_bytes;
use super::super::eval::selects;
use super::super::selector;
use super::{invalid, json_labels, json_string, kept, most, timestamp, Limited, Written};
use crate::labels::Labels;
use crate::query::{Refused, Source};

/// The prefix Prometheus' escaping of a name outside its legacy characters begins with.
const ESCAPED: &[u8] = b"U__";

/// How many characters Prometheus reads of one escaped character, its closing `_` among
/// them.
const MOST_DIGITS: usize = 6;

/// The bit Go's `lower` sets to read an ASCII letter in lower case.
const LOWER: u8 = b'x' - b'X';

/// What a read of the labels or series asks, by the names Prometheus gives its parameters.
#[derive(Debug, Clone, Copy, Default)]
pub struct Bounds<'a> {
    /// The series selectors, one each `match[]` given; every series where none is.
    pub matches: &'a [String],
    /// Where the range starts; the earliest there is where none is given.
    pub start: Option<&'a str>,
    /// Where the range ends; the latest there is where none is given.
    pub end: Option<&'a str>,
    /// The most results answered; all of them where none is given.
    pub limit: Option<&'a str>,
}

/// What a read of the labels or series found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    /// Label names, or one label's values, in order.
    Names(Vec<String>),
    /// Series, each by its labels, in label order.
    Series(Vec<Labels>),
}

impl Written for Listed {
    fn data(&self) -> String {
        let written: Vec<String> = match self {
            Self::Names(names) => names.iter().map(|name| json_string(name)).collect(),
            Self::Series(series) => series.iter().map(json_labels).collect(),
        };
        format!("[{}]", written.join(","))
    }
}

/// The names of every label the selected series hold, as `/api/v1/labels` answers them.
///
/// # Errors
///
/// `bad_data` where the limit, a time or a selector is not one.
pub fn labels(source: &dyn Source, bounds: &Bounds<'_>) -> Result<Limited<Listed>, Refused> {
    let read = Read::asked(bounds, Refused::bad_data)?;
    let names: BTreeSet<String> = read
        .found(source)
        .into_iter()
        .flat_map(Labels::into_keys)
        .collect();
    Ok(read.names(names))
}

/// The values the selected series hold for the label `name`, as the path of
/// `/api/v1/label/<name>/values` names it, `U__` escaping and all.
///
/// # Errors
///
/// `bad_data` where `name` is not a label name, or the limit, a time or a selector is not
/// one.
pub fn label_values(
    source: &dyn Source,
    name: &[u8],
    bounds: &Bounds<'_>,
) -> Result<Limited<Listed>, Refused> {
    let unescaped = unescaped(name);
    let name = std::str::from_utf8(&unescaped)
        .ok()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            Refused::bad_data(format!(
                "invalid label name: {}",
                go_quote_bytes(&unescaped)
            ))
        })?;
    let read = Read::asked(bounds, Refused::bad_data)?;
    let values: BTreeSet<String> = read
        .found(source)
        .into_iter()
        .filter_map(|mut labels| labels.remove(name))
        .collect();
    Ok(read.names(values))
}

/// The selected series, each by its labels, as `/api/v1/series` answers them.
///
/// # Errors
///
/// `bad_data` where no selector is given, or the limit, a time or a selector is not one.
pub fn series(source: &dyn Source, bounds: &Bounds<'_>) -> Result<Limited<Listed>, Refused> {
    if bounds.matches.is_empty() {
        return Err(Refused::bad_data("no match[] parameter provided"));
    }
    let read = Read::asked(bounds, |why| invalid("match[]", &why))?;
    let (series, truncated) = kept(read.found(source).into_iter().collect(), read.most);
    Ok(Limited {
        found: Listed::Series(series),
        truncated,
    })
}

/// A read's limit, range and selectors.
struct Read {
    most: Option<usize>,
    from_ms: i64,
    to_ms: i64,
    selectors: Vec<VectorSelector>,
}

impl Read {
    /// What `bounds` ask, each selector that is not one refused as `unselected` says.
    fn asked(bounds: &Bounds<'_>, unselected: fn(String) -> Refused) -> Result<Self, Refused> {
        let most = most(bounds.limit)?;
        let from_ms = bounded(bounds.start, "start", i64::MIN)?;
        let to_ms = bounded(bounds.end, "end", i64::MAX)?;
        let selectors = bounds
            .matches
            .iter()
            .map(|text| selector(text))
            .collect::<Result<Vec<_>, _>>()
            .map_err(unselected)?;
        Ok(Self {
            most,
            from_ms,
            to_ms,
            selectors,
        })
    }

    /// The labels of every series a selector takes, or of every series where none is given.
    fn found(&self, source: &dyn Source) -> BTreeSet<Labels> {
        let wanted = |labels: &Labels| {
            self.selectors.is_empty()
                || self
                    .selectors
                    .iter()
                    .any(|selector| selects(selector, labels))
        };
        source.labelled(self.from_ms, self.to_ms, &wanted)
    }

    /// `names` in order, within the limit.
    fn names(&self, names: BTreeSet<String>) -> Limited<Listed> {
        let (names, truncated) = kept(names.into_iter().collect(), self.most);
        Limited {
            found: Listed::Names(names),
            truncated,
        }
    }
}

/// The milliseconds `text` names as `parameter`, or `otherwise` where it is not given.
fn bounded(text: Option<&str>, parameter: &str, otherwise: i64) -> Result<i64, Refused> {
    text.filter(|text| !text.is_empty())
        .map_or(Ok(otherwise), |text| {
            timestamp(text).map_err(|why| invalid(parameter, &why))
        })
}

/// `name` with Prometheus' `U__` escaping undone, as its `model.UnescapeName` undoes it:
/// `__` as `_`, and `_` hex digits `_` as the character they number; `name` as it is
/// where it is not escaped, or not escaped well.
pub(super) fn unescaped(name: &[u8]) -> Vec<u8> {
    let Some(escaped) = name.strip_prefix(ESCAPED) else {
        return name.to_vec();
    };
    let mut out = Vec::with_capacity(escaped.len());
    let mut index = 0;
    while let Some(&byte) = escaped.get(index) {
        index += 1;
        if byte != b'_' {
            out.push(byte);
            continue;
        }
        match escaped.get(index) {
            None => return name.to_vec(),
            Some(b'_') => {
                out.push(b'_');
                index += 1;
                continue;
            }
            Some(_) => {}
        }
        let mut value: u32 = 0;
        let mut digits = 0;
        loop {
            let Some(&next) = escaped.get(index) else {
                return name.to_vec();
            };
            if digits >= MOST_DIGITS {
                return name.to_vec();
            }
            index += 1;
            if next == b'_' {
                let Some(character) = char::from_u32(value) else {
                    return name.to_vec();
                };
                out.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
                break;
            }
            let Some(digit) = char::from(next | LOWER).to_digit(16) else {
                return name.to_vec();
            };
            value = value * 16 + digit;
            digits += 1;
        }
    }
    out
}
