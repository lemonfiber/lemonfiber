//! `invite.decline`: what the service a household member answers an invitation at is
//! asked.
//!
//! It is handed the one media server key it switches an invitation off with and the
//! certificates the media server's internal TLS port may present, answers each by its
//! fingerprint alone, and is handed every invitation it may act on. From minor `1` it is told
//! which media server it acts on, takes a chosen password, and answers who claimed an
//! invitation, which one-time code was used and which accounts the media server locked. From
//! minor `2` it acts on invitations handed over without how the media server tells a claimed
//! account, is told which accounts were there before an invitation and removes none of those, and
//! is told whose locks for wrong passwords it may take over. From minor `3` it says whether it
//! reaches that media server, how certain it is of a chosen password, and which account it
//! switched off to end its sessions and could not switch on again.

use lemonfiber_ports::service::{
    ActedOn, Claimed, Claiming, Claims, Declinable, Declined, Declining, Invitations, KeyHeld,
    Lapsed, LockedOuts, Reaching,
};

use std::time::Duration;

use super::{CERTIFICATE_PIN, NAMED, NOWHERE, TOKEN_HASH};
use crate::conformance::Placeholder;

/// How long a chosen password may take. The decline service answers whoever chose one within 150
/// seconds, with what is certain by then, so the core is never the first to stop waiting.
pub const CLAIM_DEADLINE: Duration = Duration::from_secs(160);

/// When the conformance cases' invitation was issued: the start of 2026, in seconds since
/// the Unix epoch.
const ISSUED: u64 = 1_767_225_600;

/// When the conformance cases' invitation lapses: the start of 2100, in seconds since
/// the Unix epoch.
const LAPSES: u64 = 4_102_444_800;

/// The password the conformance cases' invitation holds, sealed: a shape nothing opens.
const SEALED: &str = "c2VhbGVkIGZvciBub2JvZHk=";

crate::contract! {
    /// `invite.decline`: the decline service.
    pub mod decline = "invite.decline" @ 1 holds [
        crate::Held::kept("refusals-and-lapses", "Refusals and lapses it recorded"),
    ] {
        impl Declining {
            /// Switch an invitation off with this key from now on, reaching the media server only over TLS presenting one of these certificates.
            fn hold(
                str key: &str,
                slice pins: &[String] as String,
                #[serde(default, skip_serializing_if = "Option::is_none")]
                #[schemars(transform = lemonfiber_ports::service::since::<1>)]
                value server: Option<ActedOn>,
            ) -> () where asks = Asked {
                key: Placeholder::Minted.written(),
                pins: vec![CERTIFICATE_PIN.to_owned()],
                server: None,
            };
            /// The key it holds and the certificates it accepts, each by its SHA-256 in lower-case hexadecimal: never the key itself.
            fn held() -> Option<KeyHeld> where asks = Asked {};
            /// Act on these invitations alone.
            fn apply_invitations(refer invitations: &Invitations as Invitations) -> () where asks = Asked {
                invitations: Invitations {
                    claimed: Some(Claimed::OwnWrites),
                    invitations: vec![Declinable {
                        token: TOKEN_HASH.to_owned(),
                        account: NOWHERE.to_owned(),
                        name: NAMED.to_owned(),
                        issued: ISSUED,
                        lapses: LAPSES,
                        sealed: SEALED.to_owned(),
                        code: false,
                        keep: false,
                    }],
                    least: None,
                },
            };
            /// Every invitation it declined.
            fn refusals() -> Vec<Declined> where asks = Asked {};
            /// Every invitation it took back, or looked at and left, as its window closed.
            fn lapses() -> Vec<Lapsed> where asks = Asked {};
            /// Choose a password for the account of the invitation a secret opens.
            fn claim(str secret: &str, str password: &str) -> Claiming where since = 1, deadline = CLAIM_DEADLINE, asks = Asked {
                secret: NAMED.to_owned(),
                password: Placeholder::Minted.written(),
            };
            /// Every claim it recorded and every one-time code it saw used.
            fn claims() -> Claims where since = 1, asks = Asked {};
            /// Every account the media server locked for wrong passwords, and how each stands.
            fn locks() -> LockedOuts where since = 1, asks = Asked {};
            /// Where it serves the page an invitation is answered on, `{token}` in its place.
            fn page() -> String where asks = Asked {};
            /// Whether it reaches the media server it acts on with the key it holds, changing nothing there.
            fn reaches() -> Reaching where since = 3, asks = Asked {};
        }
    }
}
