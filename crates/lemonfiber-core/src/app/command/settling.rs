use std::collections::BTreeMap;

/// Reading every setting, or changing some at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settling {
    /// Every setting and secret the services read.
    Read,
    /// Record a value for each setting named, checked together.
    Set {
        /// Each setting, with the value it is to hold.
        values: BTreeMap<String, String>,
        /// Each secret of a VPN login given with them, with its value once the offer is
        /// answered: tried together, and kept together with the settings or not at all.
        secrets: BTreeMap<String, Option<Entered>>,
        /// The offer being answered, as the reading of this change named it.
        agreement: Option<String>,
    },
    /// Take the operator's value away from each setting named, so each default is written
    /// again.
    Clear {
        /// The settings.
        settings: Vec<String>,
        /// The offer being answered, as the reading of this change named it.
        agreement: Option<String>,
    },
    /// Enter the value of a secret only the operator holds, which a service waits for.
    Secret {
        /// The secret, as the settings read and a service held back name it.
        secret: String,
        /// Its value.
        value: Entered,
    },
}

/// A secret's value as the operator entered it, never written where it is debugged.
#[derive(Clone, PartialEq, Eq)]
pub struct Entered(String);

impl Entered {
    /// `value`, as it was entered.
    #[must_use]
    pub const fn new(value: String) -> Self {
        Self(value)
    }

    /// The value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Written by hand so the value is never in what is debugged or logged.
impl std::fmt::Debug for Entered {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(crate::model::WITHHELD)
    }
}
