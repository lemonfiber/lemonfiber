//! What one run was asked about the credentials this stack holds.
//!
//! Five asks under one word, because they are one subject and an operator who has
//! just seen the inventory is one keystroke from wanting to act on a line of it.
//!
//! Four of them carry a name and none of them carries a value. A replacement is
//! either one lemonfiber mints — which is every credential it minted in the first
//! place — or one the operator has already changed with whoever issued it, in which
//! case what is being asked for is that the new value be read from where they put it
//! and proven before it replaces anything. Neither shape puts a secret on a command
//! line, where it would be recorded in shell history for as long as that file lives.

/// What is being asked about the credentials this stack holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asking {
    /// Every credential, what uses it, where it lives and where it stands.
    Read,
    /// Replace one, proving the replacement before the existing value stops being
    /// the one in force.
    Rotate {
        /// Which one, by the name the inventory gives it.
        credential: String,
        /// The offer being answered, where the replacement is one that takes an offer:
        /// nothing for its reading.
        agreement: Option<String>,
    },
    /// End one grant of another service's credential to a third-party plugin, read first
    /// and carried out on the offer that reading named.
    Revoke {
        /// The plugin holding the grant.
        plugin: String,
        /// The credential granted, by the setting the inventory names it by.
        credential: String,
        /// The offer being answered, or nothing for the reading.
        agreement: Option<String>,
    },
    /// Grant a third-party plugin one credential of another service that waits for a
    /// grant, read first and carried out on the offer that reading named.
    Grant {
        /// The plugin waiting for it.
        plugin: String,
        /// The credential, by the setting the inventory names it by.
        credential: String,
        /// The offer being answered, or nothing for the reading.
        agreement: Option<String>,
    },
    /// Print one stored value, which is a thing to be asked for twice.
    Reveal {
        /// Which one, by the name the inventory gives it.
        credential: String,
        /// Whether the operator has said, having been told what it costs, that they
        /// want it printed. Without this the warning is printed and the value is not.
        confirmed: bool,
    },
}

impl Asking {
    /// The name the media server's internal certificate is replaced by on every surface.
    pub const INTERNAL_CERTIFICATE: &str = "internal-certificate";
}
