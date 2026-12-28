//! An ask of the stack's that nothing fills.

use serde::Serialize;

/// A capability something asks for and nothing fills, and what asked for it.
///
/// The pair rather than the name: a capability nothing fills is a fact about the
/// stack, and a capability *`seerr` asks for* and nothing fills is a thing somebody
/// can act on. Reporting the first and leaving the second to be worked out is the
/// obscure failure at the point of use this exists instead of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unfilled {
    /// The service that asked.
    pub by: String,
    /// What it asked for.
    pub capability: String,
    /// The upstream's own API it asked in, or every API it asked in any of, where no
    /// upstream filling it declares one of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<lemonfiber_manifest::container::Apis>,
    /// The medium it asked a filler of, where nothing filling it files that medium.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<String>,
    /// The media it asked a filler of, where nothing filling it files one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media_types: Vec<String>,
    /// Where the media server that would fill it is one the request service asking does not
    /// sign a household in through, so that nobody can ask for anything: each other request
    /// service and media server installed that would fit, each as a choice of what fills a
    /// capability. Empty where none is installed, and absent where nothing fills the ask at
    /// all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<Vec<Instead>>,
}

/// One choice that would let the household sign in to its request service again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Instead {
    /// The capability whose filler is chosen.
    pub capability: String,
    /// The service that would fill it.
    pub service: String,
}

impl Unfilled {
    /// The words naming the media an ask is narrowed to, following what it asks for; none
    /// where it is narrowed to none.
    #[must_use]
    pub fn filing(files: Option<&str>, media_types: &[String]) -> String {
        let media: Vec<&str> = files
            .into_iter()
            .chain(media_types.iter().map(String::as_str))
            .collect();
        if media.is_empty() {
            String::new()
        } else {
            format!(" filing {}", media.join(" or "))
        }
    }
}

impl std::fmt::Display for Unfilled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let filing = Self::filing(self.files.as_deref(), &self.media_types);
        match &self.native {
            Some(apis) => write!(
                f,
                "{} asks for {}{filing} in {api} and nothing filling it talks {api}",
                self.by,
                self.capability,
                api = apis.said()
            ),
            None => write!(
                f,
                "{} asks for {}{filing} and nothing fills it",
                self.by, self.capability
            ),
        }
    }
}
