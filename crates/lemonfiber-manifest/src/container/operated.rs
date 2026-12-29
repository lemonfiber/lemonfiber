//! A service the operator may run in the place of the one lemonfiber would: from which
//! release on, in which majors, and where such a server says who it is.

use serde::{Deserialize, Serialize};

/// The field a service declares it in.
pub(super) const FIELD: &str = "own";

/// What a service declares where the operator may run it instead of lemonfiber.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceOwn")]
pub struct Own {
    /// The oldest release it is connected at, as numbers separated by `.`.
    pub from: String,
    /// Every major its recordings prove, the first number of a release.
    pub majors: Vec<u32>,
    /// Where it says who it is to somebody who has not signed in.
    pub told_at: ToldAt,
}

/// Where a server says who it is: a path answered with JSON, and where in that JSON each
/// part is, as a JSON pointer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceOwnToldAt")]
pub struct ToldAt {
    /// The path, from `/`.
    pub path: String,
    /// Where the id it tells itself apart by is.
    pub id: String,
    /// Where the release it runs is.
    pub version: String,
    /// Where the name its owner gave it is.
    pub name: String,
}

/// How a release stands against the ones a service is connected at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// It is one of them.
    Yes,
    /// It is older than the oldest.
    Older,
    /// It is of a major its recordings do not prove, or opens with no number.
    Unproven,
}

impl Own {
    /// How the release `version` stands against the ones it is connected at.
    #[must_use]
    pub fn takes(&self, version: &str) -> Taken {
        let release = numbers(version);
        let Some(major) = release.first() else {
            return Taken::Unproven;
        };
        if release < numbers(&self.from) {
            Taken::Older
        } else if self.majors.contains(major) {
            Taken::Yes
        } else {
            Taken::Unproven
        }
    }
}

/// The numbers `version` opens with, up to its first part that is none.
fn numbers(version: &str) -> Vec<u32> {
    version
        .trim()
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect()
}

/// Whether `pointer` is a JSON pointer to a part of an answer rather than to the whole.
fn points(pointer: &str) -> bool {
    pointer.len() > 1 && pointer.starts_with('/')
}

/// Each way `own` says nothing a server could be connected by, as the part of the field it
/// names and what.
pub(super) fn unconnectable(own: &Own) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    let from = numbers(&own.from);
    if from.len() != own.from.split('.').count() {
        found.push((
            ".from",
            format!(
                "{} is no release: it is numbers separated by a dot",
                own.from
            ),
        ));
    } else if !from.first().is_some_and(|major| own.majors.contains(major)) {
        found.push((
            ".majors",
            format!(
                "does not name the major of {}, the oldest release",
                own.from
            ),
        ));
    }
    let told = &own.told_at;
    if !told.path.starts_with('/')
        || told
            .path
            .chars()
            .any(|letter| letter.is_whitespace() || matches!(letter, '?' | '#'))
    {
        found.push((
            ".told_at.path",
            format!(
                "{} is no path: it starts with / and holds no space, ? or #",
                told.path
            ),
        ));
    }
    for (part, pointer) in [
        (".told_at.id", &told.id),
        (".told_at.version", &told.version),
        (".told_at.name", &told.name),
    ] {
        if !points(pointer) {
            found.push((
                part,
                format!("{pointer} is no JSON pointer to a part of the answer"),
            ));
        }
    }
    found
}
