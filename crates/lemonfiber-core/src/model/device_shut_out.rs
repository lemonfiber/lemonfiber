//! What keeping somebody's lost device out came to, where no new way in could be made for them.

use serde::Serialize;

/// What is done about a lost device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ShutOutBy {
    /// The person's account is switched off, so nobody gets in with it.
    SwitchOff,
    /// Only what lemonfiber itself holds open for the person is ended, and the request service
    /// is asked to sign everybody out. The media server is asked nothing.
    EndHere,
}

impl ShutOutBy {
    /// Its word, as an offer holds it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::SwitchOff => "switch-off",
            Self::EndHere => "end-here",
        }
    }
}

/// A lost device kept out as far as that goes, asked for with a reset that cannot be made now.
/// Answered over the web API alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct DeviceShutOut {
    /// Whose device it is.
    pub name: String,
    /// Why no new way in can be made for them.
    pub why: String,
    /// What is done instead.
    pub does: ShutOutBy,
    /// What that is, what it costs them and everybody else, and what stays open, as it is shown.
    pub said: String,
    /// Whether this is what would be done, nothing having been changed.
    pub rehearsed: bool,
    /// The name of this reading, which is the yes to it and to nothing else. Absent once it was
    /// done.
    pub offer: Option<String>,
}
