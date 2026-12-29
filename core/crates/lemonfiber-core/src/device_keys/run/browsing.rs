//! Every refusal a browser's device key and the authenticator metadata it is read against
//! can meet, each in its own words.

use crate::error::codes::device::{
    BROWSER_ATTESTATION_UNVERIFIED, COUNT_DID_NOT_RISE, METADATA_DATED, METADATA_OLDER,
    METADATA_UNVERIFIED, MODEL_COMPROMISED, MODEL_UNLISTED, NOT_ES256, NOT_METADATA,
    NOT_THE_CONSOLE, NO_ATTACHMENT, NO_BROWSER_ATTESTATION, NO_METADATA, SYNCED_PASSKEY,
    UNTRUSTED_MODEL, USER_NOT_VERIFIED,
};
use crate::error::{Problem, Remedy};
use crate::PRODUCT;

use super::super::attestation::webauthn::Unmade;
use super::super::authenticator::SETTING;
use super::super::metadata::{Unread, SIGNER};

/// Where the operator downloads the authenticator metadata file.
pub const DOWNLOADED_FROM: &str = "https://mds3.fidoalliance.org/";

/// How the operator imports the authenticator metadata file at the command line.
fn importing() -> String {
    format!(
        "Download the file from {DOWNLOADED_FROM} and import it with {PRODUCT} device-key \
         metadata <file>, or from the console"
    )
}

/// The refusal a browser's registration meets for `why`.
pub(super) fn unmade(why: &Unmade) -> Problem {
    match why {
        Unmade::NoAttestation => Problem::new(
            NO_BROWSER_ATTESTATION,
            "The browser sent no attestation of where the key lives",
            "It sent none, or one the authenticator signed with the very key it made, so \
             nothing vouches that the key was made in an authenticator's hardware.",
            Remedy::new(
                "Register with a security key or a platform authenticator whose maker attests \
                 it, and let the browser pass its attestation on when asked",
            ),
        ),
        Unmade::Unverified => Problem::new(
            BROWSER_ATTESTATION_UNVERIFIED,
            "The browser's attestation does not verify",
            "It does not verify, or it chains to no attestation root the imported \
             authenticator metadata lists for its model.",
            Remedy::new(
                "Register again with the same authenticator; if it is refused again, import \
                 the newest authenticator metadata file and try once more",
            ),
        ),
        Unmade::Synced => Problem::new(
            SYNCED_PASSKEY,
            "That key is a passkey that may be copied to other devices",
            "A device key has to stay in the one authenticator that made it, and the \
             authenticator says this one may be copied to the account's other devices.",
            Remedy::new(
                "Register a security key, or choose to keep the key on this device only when \
                 the browser asks where to save it",
            ),
        ),
        Unmade::UserNotVerified => user_not_verified(),
        Unmade::NotTheConsole => not_the_console(),
        Unmade::NotEs256 => Problem::new(
            NOT_ES256,
            "The authenticator made a key other than a P-256 key",
            "A device key is an elliptic-curve key on the P-256 curve, and no other kind.",
            Remedy::new("Register a security key or platform authenticator that makes P-256 keys"),
        ),
        Unmade::NoMetadata => Problem::new(
            NO_METADATA,
            "No authenticator metadata is imported",
            format!(
                "A browser's key is read against the file the FIDO Alliance's Metadata Service \
                 publishes, which says where each authenticator model keeps its keys, and \
                 {PRODUCT} fetches nothing to learn it."
            ),
            Remedy::new(importing()),
        ),
        Unmade::Unlisted(model) => Problem::new(
            MODEL_UNLISTED,
            format!("The authenticator metadata imported does not list the model {model}"),
            "Nothing then says where that model keeps its keys.",
            Remedy::new(
                "Import the newest authenticator metadata file; if it still does not list the \
                 model, register a different security key",
            ),
        ),
        Unmade::NoAttachment(model) => Problem::new(
            NO_ATTACHMENT,
            format!("The authenticator metadata does not say where the model {model} is"),
            "It says neither that the model is built into a device nor that it is a separate \
             security key, so its backing cannot be said.",
            Remedy::new("Register a different security key or platform authenticator"),
        ),
        Unmade::Compromised(model) => Problem::new(
            MODEL_COMPROMISED,
            format!("The authenticator metadata says the model {model} is compromised"),
            "Its latest word on the model is that it is revoked, that its attestation key \
             leaked, or that its keys or its check of the user can be got round.",
            Remedy::new("Register a different security key or platform authenticator"),
        ),
        Unmade::Untrusted(model) => Problem::new(
            UNTRUSTED_MODEL,
            format!("The authenticator model {model} is not one this stack trusts"),
            format!(
                "A browser's key is registered only from a model the operator has added to \
                 {SETTING}."
            ),
            Remedy::new(format!(
                "If it is one you hold, add {model} to the models already trusted"
            ))
            .with_detail(format!(
                "{PRODUCT} settings set {SETTING}=<models, comma-separated>"
            )),
        ),
    }
}

/// The authenticator did not verify the user.
#[must_use]
pub fn user_not_verified() -> Problem {
    Problem::new(
        USER_NOT_VERIFIED,
        "The authenticator did not check who was using it",
        "It checked no code, fingerprint or face, so whoever holds it could prove the operator.",
        Remedy::new(
            "Set a code or a fingerprint on the security key, or unlock the device the \
             authenticator is built into, and try again",
        ),
    )
}

/// The browser made a key or a signature somewhere other than this console.
#[must_use]
pub fn not_the_console() -> Problem {
    Problem::new(
        NOT_THE_CONSOLE,
        "That was made for another site than this console",
        "The browser made it at another address, or for another site, than the console's own \
         as this stack serves it.",
        Remedy::new("Open the console at its own address, by its name over https, and try again"),
    )
}

/// The refusal an import of authenticator metadata meets for `why`.
pub(super) fn unread(why: Unread) -> Problem {
    match why {
        Unread::NotMetadata => Problem::new(
            NOT_METADATA,
            "That file is not signed authenticator metadata",
            "It is not the file the FIDO Alliance's Metadata Service publishes.",
            Remedy::new(format!(
                "Download the file from {DOWNLOADED_FROM} and import it as it came, unchanged"
            )),
        ),
        Unread::Unverified | Unread::NotTheService => Problem::new(
            METADATA_UNVERIFIED,
            "That file's signature does not verify",
            format!(
                "Its signature does not verify, it was not signed by a certificate issued to \
                 {SIGNER}, or that certificate does not chain to the GlobalSign root certificate \
                 this build ships, the one root {PRODUCT} reads it against. It was changed, or it \
                 is not the Metadata Service's."
            ),
            Remedy::new(format!(
                "Download the file again from {DOWNLOADED_FROM} and import it as it came"
            )),
        ),
        Unread::Dated => Problem::new(
            METADATA_DATED,
            "A certificate that file is signed under is outside its dates",
            "It has expired or is not valid yet, by this machine's clock.",
            Remedy::new(format!(
                "Check this machine's clock, then download the newest file from \
                 {DOWNLOADED_FROM} and import it"
            )),
        ),
    }
}

/// The file offered, numbered `offered`, is older than the one kept, numbered `kept`.
pub(super) fn older(kept: u64, offered: u64) -> Problem {
    Problem::new(
        METADATA_OLDER,
        format!("That file is numbered {offered}, older than the {kept} already imported"),
        "Importing it would bring back what the newer file changed.",
        Remedy::new(format!(
            "Download the newest file from {DOWNLOADED_FROM} and import that"
        )),
    )
}

/// A browser's assertion carried a sign count that did not rise.
pub(super) fn count_did_not_rise(name: &str) -> Problem {
    Problem::new(
        COUNT_DID_NOT_RISE,
        format!("The device key named {name} counted no higher than its last signature"),
        "An authenticator counts every signature it makes, and this count did not rise, which \
         is what a copy of the authenticator would show. Nothing was minted, and the operator \
         was alerted.",
        Remedy::new(
            "If nobody copied the security key, revoke the device key and register it again",
        ),
    )
}
