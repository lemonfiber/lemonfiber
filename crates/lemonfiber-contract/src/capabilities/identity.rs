//! `identity.source`: what an identity source is asked, the service whose accounts the
//! household signs in with.
//!
//! Its first-run setup; the household's accounts, who somebody is by name and password,
//! and whether a signed-in account still stands; invitations made, reset, taken back and
//! withdrawn; the libraries and the certificates an account's limits are said in, and the
//! country they are named for; what one account may watch; switching an account off; the
//! devices signed in to one; whether a new device signs in by a code; and a member signed in
//! by a code the outside service holding the accounts issues; and whether an account opens
//! without a password.

use lemonfiber_ports::service::{
    Allowed, Certificate, HoldAside, Household, Invited, MediaServer, Member, NamedLibrary,
    Opening, PasswordsChanged, Session, SignInCode, Signed, Unrated,
};
use lemonfiber_ports::Instant;

use crate::conformance::Placeholder;

/// The name the conformance cases invite somebody under.
const INVITED: &str = "conformance-member";

/// A moment before any account was made.
const LONG_AGO: Instant = Instant::from_seconds(946_684_800);

/// The age limit the conformance cases set on the invited account.
const AGE_LIMIT: u32 = 12;

/// The string at `pointer` in this contract's answer to `operation`.
fn earlier(operation: &str, pointer: &str) -> String {
    Placeholder::answer(source::CAPABILITY, source::MAJOR, operation, pointer).written()
}

/// The invited account's id.
fn invited() -> String {
    earlier("invite", "/id")
}

/// The device a conformance case signs in from.
fn device(case: &str) -> String {
    format!("conformance-{case}")
}

crate::contract! {
    /// `identity.source`: an identity source.
    pub mod source = "identity.source" @ 1 holds [
        crate::Held::kept("accounts", "Accounts and their passwords"),
        crate::Held::kept("invitations", "Invitations still open"),
    ] {
        impl MediaServer {
            /// Whether its first-run setup is done.
            fn startup_completed() -> bool where asks = Asked {};
            /// Create its first administrator.
            fn create_admin(str name: &str, str password: &str) -> () where asks = Asked {
                name: Placeholder::Upstream("username".to_owned()).written(),
                password: Placeholder::Upstream("password".to_owned()).written(),
            };
            /// Change its administrator's password, signed in with the one in force.
            fn replace_admin_password(str replacement: &str) -> () where asks = Asked {
                replacement: Placeholder::MintedUpstream("password".to_owned()).written(),
            };
        }
        impl Household {
            /// Every account.
            fn household() -> Vec<Member> where asks = Asked {};
            /// Who somebody is, by name and password, signing in from one device.
            fn whoever(str name: &str, str password: &str, str device: &str) -> Option<Signed> where secret = &["/token"], asks = Asked {
                name: Placeholder::Upstream("username".to_owned()).written(),
                password: Placeholder::Upstream("password".to_owned()).written(),
                device: device("whoever"),
            };
            /// Whether a signed-in account still stands.
            fn standing(refer signed: &Signed as Signed) -> bool where asks = Asked {
                signed: Signed {
                    id: earlier("whoever", "/id"),
                    token: earlier("whoever", "/token"),
                },
            };
            /// Make an account for somebody invited, holding a password where one is given.
            fn invite(
                str name: &str,
                #[serde(default, skip_serializing_if = "Option::is_none")]
                #[schemars(transform = lemonfiber_ports::service::since::<3>)]
                opt_str password: Option<&str>,
            ) -> Member where asks = Asked { name: INVITED.to_owned(), password: None };
            /// Set the first password on an unclaimed account, signed in as it.
            fn claim(str name: &str, str password: &str, str device: &str) -> bool where asks = Asked {
                name: INVITED.to_owned(),
                password: Placeholder::Minted.written(),
                device: device("claim"),
            };
            /// Take an unclaimed invitation back.
            fn unclaim(str id: &str) -> () where asks = Asked { id: invited() };
            /// Give an account a password in place of its own, ending every session it has. Where
            /// `owed`, it administers the server when this is done, whether or not it does now;
            /// otherwise one that administers the server is refused and nothing of it changes.
            fn reset(str id: &str, str password: &str, value owed: bool) -> () where since = 3, asks = Asked {
                id: invited(),
                password: Placeholder::Minted.written(),
                owed: false,
            };
            /// Put back what a hold set aside of an account no password opens, and change nothing else.
            fn unhold(str id: &str, refer aside: &HoldAside as HoldAside) -> () where since = 3, asks = Asked {
                id: invited(),
                aside: HoldAside { provider: "own".to_owned(), allowed: 5 },
            };
            /// When each invitation since a moment was sent.
            fn when_invited(value since: Instant) -> Vec<Invited> where asks = Asked {
                since: LONG_AGO,
            };
            /// Each account whose password was changed since a moment, and whether the record reaches back to it.
            fn passwords_changed(value since: Instant) -> PasswordsChanged where since = 3, asks = Asked {
                since: LONG_AGO,
            };
            /// The libraries.
            fn libraries() -> Vec<NamedLibrary> where asks = Asked {};
            /// The certificates its rating table names.
            fn ratings() -> Vec<Certificate> where asks = Asked {};
            /// The country its rating table names certificates for.
            fn country() -> Option<String> where asks = Asked {};
            /// Set what one account may watch.
            fn allow(str id: &str, refer allowed: &Allowed as Allowed) -> () where asks = Asked {
                id: invited(),
                allowed: Allowed {
                    libraries: None,
                    age_limit: Some(AGE_LIMIT),
                    unrated: Some(Unrated::HeldBack),
                },
            };
            /// Put an account where its person can claim it.
            fn claimable(str id: &str, refer allowed: &Allowed as Allowed) -> () where asks = Asked {
                id: invited(),
                allowed: Allowed {
                    libraries: Some(Vec::new()),
                    age_limit: None,
                    unrated: None,
                },
            };
            /// Switch an account off. One that administers the service loses that role with it; the
            /// only one that does is refused and stays as it is. From minor 2 its count of wrong
            /// passwords is put at none, also where it is off already.
            fn suspend(str id: &str) -> () where asks = Asked { id: invited() };
            /// The devices signed in to one account.
            fn sessions(str member: &str) -> Vec<Session> where asks = Asked {
                member: earlier("household", "/0/id"),
            };
            /// Whether a new device signs in by a code.
            fn signs_devices_in() -> bool where asks = Asked {};
            /// Withdraw an account.
            fn withdraw(str id: &str) -> () where asks = Asked { id: invited() };
            /// A code the outside service holding the accounts issues for a device to sign in by.
            fn sign_in_by_code(str device: &str) -> SignInCode where since = 1, asks = Asked {
                device: device("sign_in_by_code"),
            };
            /// The member an approved code proved.
            fn signed_by_code(str id: &str) -> Option<Signed> where since = 1, secret = &["/token"], asks = Asked {
                id: earlier("sign_in_by_code", "/id"),
            };
            /// Whether an account opens without a password, told by signing in to it once. The
            /// session is ended at once and the count of wrong passwords stands as it stood; a
            /// try that opens leaves the mark of a sign-in on the account.
            fn opens_without_password(str id: &str) -> Opening where since = 2, asks = Asked { id: invited() };
            /// Have an account the server never locks locked after a number of wrong passwords,
            /// counted from none in the same write. One it locks already keeps its number, and
            /// one held closed for the moment is refused.
            fn lock_after(str id: &str, value wrong: u32) -> () where since = 4, asks = Asked {
                id: invited(),
                wrong: 5,
            };
        }
    }
}
