//! Where what is said of a media server the operator runs is carried.

use lemonfiber_api::actions::{Arguments, Handed};
use lemonfiber_core::app::{Command, Connecting, Leaving, Linking, Owning, SigningIn};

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

fn leaving(command: &Command) -> Option<&Leaving> {
    match command {
        Command::Wiring(Linking::Own(Owning::Disconnect(leaving))) => Some(leaving),
        _ => None,
    }
}

/// Whether `command` answers `offer`.
pub(super) fn agrees(command: &Command, offer: &str) -> bool {
    let agreement = connecting(command)
        .and_then(|one| one.agreement.as_deref())
        .or_else(|| leaving(command)?.agreement.as_deref());
    agreement == Some(offer)
}

fn carries_names(command: &Command) -> bool {
    leaving(command).is_some_and(|one| one.remove == ["ana"])
}

fn give_names(given: &mut Arguments) {
    given.names = vec!["ana".to_owned()];
}

fn carries_forget(command: &Command) -> bool {
    leaving(command).is_some_and(|one| one.forget)
}

fn give_forget(given: &mut Arguments) {
    given.forget = Some(true);
}

fn carries_address(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.address == ADDRESS)
}

fn give_address(given: &mut Arguments) {
    given.address = Some(ADDRESS.to_owned());
}

fn carries_household_address(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.household.as_deref() == Some(ADDRESS))
}

fn give_household_address(given: &mut Arguments) {
    given.household_address = Some(ADDRESS.to_owned());
}

fn carries_certificate(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.certificate.as_deref() == Some(CERTIFICATE))
}

fn give_certificate(given: &mut Arguments) {
    given.certificate = Some(CERTIFICATE.to_owned());
}

fn carries_server_password(command: &Command) -> bool {
    signing_in(command).is_some_and(|one| one.password == PASSWORD)
}

fn give_server_password(given: &mut Arguments) {
    given.server_password = Some(Handed(PASSWORD.to_owned()));
}

fn carries_folder_there(command: &Command) -> bool {
    matches!(command, Command::Wiring(Linking::Own(Owning::Folder(there))) if there == "/media")
}

fn give_folder_there(given: &mut Arguments) {
    given.folder_there = Some("/media".to_owned());
}

fn carries_agree_start_over(command: &Command) -> bool {
    connecting(command).is_some_and(|one| one.agree_start_over)
        || matches!(command, Command::Wiring(Linking::Own(Owning::Disconnect(one))) if one.agree_start_over)
}

fn give_agree_start_over(given: &mut Arguments) {
    given.agree_start_over = Some(true);
}

/// Every argument such a server is connected, let in, moved, asked about its folders or left
/// with.
pub(super) const SWEEPS: [super::Sweep; 8] = [
    (
        "agree_start_over",
        give_agree_start_over,
        carries_agree_start_over,
    ),
    ("folder_there", give_folder_there, carries_folder_there),
    ("names", give_names, carries_names),
    ("forget", give_forget, carries_forget),
    ("address", give_address, carries_address),
    (
        "household_address",
        give_household_address,
        carries_household_address,
    ),
    ("certificate", give_certificate, carries_certificate),
    (
        "server_password",
        give_server_password,
        carries_server_password,
    ),
];
