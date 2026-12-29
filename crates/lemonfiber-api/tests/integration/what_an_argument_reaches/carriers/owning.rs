//! Where what is said of a media server the operator runs is carried.

use lemonfiber_api::actions::{Arguments, Handed};
use lemonfiber_core::app::{Command, Connecting, Linking, Owning, SigningIn};

const ADDRESS: &str = "https://films.example.org";
const CERTIFICATE: &str = "0011";
const PASSWORD: &str = "a-typed-password";

fn connecting(command: &Command) -> Option<&Connecting> {
    match command {
        Command::Wiring(Linking::Own(Owning::Connect(connecting) | Owning::Move(connecting))) => {
            Some(connecting)
        }
        _ => None,
    }
}

/// The sign-in `command` carries, where it carries one.
pub(super) fn signing_in(command: &Command) -> Option<&SigningIn> {
    match command {
        Command::Wiring(Linking::Own(Owning::LetIn(signing_in))) => signing_in.as_ref(),
        _ => None,
    }
}

/// Whether `command` answers `offer`.
pub(super) fn agrees(command: &Command, offer: &str) -> bool {
    connecting(command).is_some_and(|one| one.agreement.as_deref() == Some(offer))
}

pub(super) fn carries_address(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.address == ADDRESS)
}

pub(super) fn give_address(given: &mut Arguments) {
    given.address = Some(ADDRESS.to_owned());
}

pub(super) fn carries_household_address(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.household.as_deref() == Some(ADDRESS))
}

pub(super) fn give_household_address(given: &mut Arguments) {
    given.household_address = Some(ADDRESS.to_owned());
}

pub(super) fn carries_certificate(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.certificate.as_deref() == Some(CERTIFICATE))
}

pub(super) fn give_certificate(given: &mut Arguments) {
    given.certificate = Some(CERTIFICATE.to_owned());
}

pub(super) fn carries_server_password(command: &Command) -> bool {
    signing_in(command).is_some_and(|one| one.password == PASSWORD)
}

pub(super) fn give_server_password(given: &mut Arguments) {
    given.server_password = Some(Handed(PASSWORD.to_owned()));
}
