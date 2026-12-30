//! Why something is as it is, kept apart from the lines a service wrote that say so.

use serde::{Deserialize, Serialize, Serializer};

/// What stands between a reason and the lines it quotes, where both are said.
const QUOTED: &str = ", and it last said: ";

/// What stands between two lines of a service quoted after one reason.
const BESIDE: &str = " | ";

/// What stands between one part and the next.
const NEXT: &str = "; ";

/// One reason, and the lines of a service it quotes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Part {
    /// Why, in lemonfiber's words.
    why: String,
    /// The lines, oldest first, as the service wrote them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lines: Vec<String>,
}

/// Why something is as it is: one part or several, each a reason and the lines of a service
/// it quotes.
///
/// It has no text of its own: a caller asks for [`Self::why`], which no line is in, or for
/// [`Self::to_the_operator`]. Written out it is what the operator is told, so a report is
/// handed to anybody else only [`Self::without_lines`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(Vec<Part>);

impl Reason {
    /// `why`, quoting `lines`.
    #[must_use]
    pub fn quoting(why: impl Into<String>, lines: Vec<String>) -> Self {
        Self(vec![Part {
            why: why.into(),
            lines,
        }])
    }

    /// Every part of `reasons`, one after the other.
    #[must_use]
    pub fn all(reasons: impl IntoIterator<Item = Self>) -> Self {
        Self(reasons.into_iter().flat_map(|one| one.0).collect())
    }

    /// The reason led in by `words`.
    #[must_use]
    pub fn led_by(mut self, words: &str) -> Self {
        if let Some(first) = self.0.first_mut() {
            first.why.insert_str(0, words);
        }
        self
    }

    /// The reason followed by `words`, before any line it quotes.
    #[must_use]
    pub fn followed_by(mut self, words: &str) -> Self {
        if let Some(last) = self.0.last_mut() {
            last.why.push_str(words);
        }
        self
    }

    /// The reason, and every line it quotes, each as `said` says it.
    #[must_use]
    pub fn worded(self, said: &dyn Fn(&str) -> String) -> Self {
        Self(
            self.0
                .into_iter()
                .map(|part| Part {
                    why: said(&part.why),
                    lines: part.lines.iter().map(|line| said(line)).collect(),
                })
                .collect(),
        )
    }

    /// The reason without the lines it quotes, as a key or a member is handed it.
    #[must_use]
    pub fn without_lines(self) -> Self {
        Self(
            self.0
                .into_iter()
                .map(|part| Part {
                    lines: Vec::new(),
                    ..part
                })
                .collect(),
        )
    }

    /// Why, in lemonfiber's words alone.
    #[must_use]
    pub fn why(&self) -> String {
        let whys: Vec<&str> = self.0.iter().map(|part| part.why.as_str()).collect();
        whys.join(NEXT)
    }

    /// Every line it quotes.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.0
            .iter()
            .flat_map(|part| part.lines.iter().cloned())
            .collect()
    }

    /// Why, and after each reason the lines it quotes: what only the operator is told.
    #[must_use]
    pub fn to_the_operator(&self) -> String {
        let said: Vec<String> = self
            .0
            .iter()
            .map(|part| {
                if part.lines.is_empty() {
                    part.why.clone()
                } else {
                    format!("{}{QUOTED}{}", part.why, part.lines.join(BESIDE))
                }
            })
            .collect();
        said.join(NEXT)
    }
}

impl From<String> for Reason {
    fn from(why: String) -> Self {
        Self::quoting(why, Vec::new())
    }
}

impl From<&String> for Reason {
    fn from(why: &String) -> Self {
        Self::from(why.clone())
    }
}

impl From<&str> for Reason {
    fn from(why: &str) -> Self {
        Self::from(why.to_owned())
    }
}

impl Serialize for Reason {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_the_operator())
    }
}

impl schemars::JsonSchema for Reason {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        String::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(generator)
    }
}

/// A reason as a record on disk keeps it: each part with its lines apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Recorded(Vec<Part>);

impl From<Reason> for Recorded {
    fn from(reason: Reason) -> Self {
        Self(reason.0)
    }
}

impl From<Recorded> for Reason {
    fn from(recorded: Recorded) -> Self {
        Self(recorded.0)
    }
}

#[cfg(test)]
mod tests;
