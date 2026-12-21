//! What a service's `stand_ins` file says answers as a host outside the stack while its
//! recordings are taken: the port it is reached on, whether over TLS, the headers every
//! answer carries and each answer.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use serde::Deserialize;

/// The most a stand-in's file may hold, in bytes.
pub const MOST: usize = 64 * 1024;

/// What a status an answer holds lies within.
const STATUSES: std::ops::RangeInclusive<u16> = 100..=599;

/// What joins a query parameter's name and the value it holds.
const HOLDS: char = '=';

/// The header naming what an answer's text is.
const CONTENT_TYPE: &str = "Content-Type";

/// One host outside the stack, as its stand-in's file says it answers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoodFor {
    /// The port the service reaches the host on.
    pub port: u16,
    /// Whether the service reaches it over TLS.
    pub tls: bool,
    /// Each header every answer carries, by its name.
    pub headers: BTreeMap<String, String>,
    /// Each question it answers; any other is refused.
    pub answers: Vec<Answer>,
}

/// One question a stand-in answers, and what it answers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    /// The method it is asked with.
    pub method: String,
    /// The path it is asked at.
    pub path: String,
    /// A query parameter it is asked with and the value it holds, as `<name>=<value>`,
    /// where one names what is asked at that path.
    #[serde(default)]
    pub query: Option<String>,
    /// The status it answers with.
    pub status: u16,
    /// What it answers, where the answer has a body of JSON.
    #[serde(default)]
    pub body: Option<serde_json::Value>,
    /// What it answers as it is written, where the answer has a body of anything else,
    /// under the `Content-Type` the stand-in's headers name.
    #[serde(default)]
    pub text: Option<String>,
}

impl Answer {
    /// The query parameter it is asked with and the value it holds, where it names one.
    #[must_use]
    pub fn asked_with(&self) -> Option<(&str, &str)> {
        self.query
            .as_deref()
            .and_then(|query| query.split_once(HOLDS))
    }
}

/// Whether `file` is a relative path naming nothing above where it starts, as a stand-in's
/// file beneath the plugin's source is named.
#[must_use]
pub fn beneath(file: &str) -> bool {
    !file.is_empty()
        && Path::new(file)
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

/// The stand-in `bytes` say, a file of [`MOST`] bytes at most.
///
/// # Errors
///
/// Why it is not one: larger than [`MOST`], not of its shape, a path that does not begin
/// with `/`, a status no HTTP answer carries, an answer holding both a body and text or
/// text its headers name no `Content-Type` for, or a query that does not name a parameter.
pub fn read(bytes: &[u8]) -> Result<StoodFor, String> {
    if bytes.len() > MOST {
        return Err(format!(
            "holds {} bytes, past the {MOST} a stand-in may hold",
            bytes.len()
        ));
    }
    let stood: StoodFor = serde_json::from_slice(bytes)
        .map_err(|error| format!("is not a stand-in of port, tls, headers and answers: {error}"))?;
    for answer in &stood.answers {
        let asked = format!("{} {}", answer.method, answer.path);
        if !answer.path.starts_with('/') {
            return Err(format!("answers {asked}, a path not beginning with /"));
        }
        if !STATUSES.contains(&answer.status) {
            return Err(format!(
                "answers {asked} with {}, which is no HTTP status",
                answer.status
            ));
        }
        if answer.body.is_some() && answer.text.is_some() {
            return Err(format!("answers {asked} with both a body and text"));
        }
        if answer.text.is_some()
            && !stood
                .headers
                .keys()
                .any(|name| name.eq_ignore_ascii_case(CONTENT_TYPE))
        {
            return Err(format!(
                "answers {asked} with text, and its headers name no {CONTENT_TYPE} for it"
            ));
        }
        if answer.query.is_some() && answer.asked_with().is_none_or(|(name, _)| name.is_empty()) {
            return Err(format!(
                "answers {asked} asked with a query that names no parameter, written \
                 <name>{HOLDS}<value>"
            ));
        }
    }
    Ok(stood)
}

#[cfg(test)]
mod tests;
