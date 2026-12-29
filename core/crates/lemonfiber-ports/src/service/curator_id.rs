//! The curator's own id for something it holds, kept as opaque text.

use std::borrow::Cow;
use std::fmt;
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The minor of `library.curate@1` from which a curator answers its own ids as text.
pub const TEXT_IDS: u32 = 11;

/// The minor of `subtitles.fetch@1` from which a finder takes a curator's ids as text.
pub const SUBTITLE_TEXT_IDS: u32 = 3;

/// What a curator answered an id empty with is refused as.
const EMPTY: &str = "a curator's own id is never empty";

/// The curator's own id for something it holds of its media: a title, a part of one, a
/// queue entry or a file. Opaque text, compared and shown as the text it is.
///
/// A curator declaring minor [`TEXT_IDS`] or higher answers it as text. One declaring a
/// lower minor answers an integer, which is read as its decimal text and written back as
/// the integer it answered, so that curator is asked as it always was.
#[derive(Debug, Clone)]
pub struct CuratorId {
    text: String,
    answered: Form,
}

/// The form an id crossed the wire in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Text,
    Integer(i64),
}

impl CuratorId {
    /// The id `text` names, written as text.
    #[must_use]
    pub fn named(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            answered: Form::Text,
        }
    }

    /// The id a curator answered as the integer `number`, as one declaring a minor before
    /// the one that takes text answers it, written back as that integer.
    #[must_use]
    pub fn integer(number: i64) -> Self {
        Self {
            text: number.to_string(),
            answered: Form::Integer(number),
        }
    }

    /// Whether the curator answered it as an integer, so an adapter declaring a minor before
    /// it takes text can be handed it.
    #[must_use]
    pub const fn answered_as_integer(&self) -> bool {
        matches!(self.answered, Form::Integer(_))
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl From<i64> for CuratorId {
    fn from(number: i64) -> Self {
        Self::named(number.to_string())
    }
}

impl From<&str> for CuratorId {
    fn from(text: &str) -> Self {
        Self::named(text)
    }
}

impl From<String> for CuratorId {
    fn from(text: String) -> Self {
        Self::named(text)
    }
}

impl fmt::Display for CuratorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq for CuratorId {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for CuratorId {}

impl Hash for CuratorId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl PartialOrd for CuratorId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CuratorId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.text.cmp(&other.text)
    }
}

impl Serialize for CuratorId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.answered {
            Form::Text => serializer.serialize_str(&self.text),
            Form::Integer(number) => serializer.serialize_i64(number),
        }
    }
}

/// What a curator may answer an id as.
#[derive(Deserialize)]
#[serde(untagged)]
enum Answered {
    Integer(i64),
    Text(String),
}

impl<'de> Deserialize<'de> for CuratorId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Answered::deserialize(deserializer)? {
            Answered::Integer(number) => Ok(Self::integer(number)),
            Answered::Text(text) if text.is_empty() => Err(serde::de::Error::custom(EMPTY)),
            Answered::Text(text) => Ok(Self::named(text)),
        }
    }
}

impl schemars::JsonSchema for CuratorId {
    fn schema_name() -> Cow<'static, str> {
        "CuratorId".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        TextFrom::<TEXT_IDS>::json_schema(generator)
    }
}

/// The schema of a [`CuratorId`] a capability takes as text from its minor `MINOR`.
pub struct TextFrom<const MINOR: u32>;

impl<const MINOR: u32> schemars::JsonSchema for TextFrom<MINOR> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("CuratorIdFrom{MINOR}").into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut text = schemars::json_schema!({ "type": "string", "minLength": 1 });
        crate::service::since::<MINOR>(&mut text);
        schemars::json_schema!({
            "description": format!(
                "The curator's own id for something it holds: text from minor {MINOR}, and the \
                 integer an adapter declaring a lower minor answers, asked back as it was \
                 answered."
            ),
            "anyOf": [text, { "type": "integer", "format": "int64" }],
        })
    }
}

#[cfg(test)]
mod tests;
