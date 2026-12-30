//! What was asked about a media server the operator runs themselves.

use lemonfiber_core::app::{Command, Connecting, Leaving, Linking, Owning, SigningIn};

use lemonfiber::cli::{MediaServerCommand, Wired};

/// What the password of a sign-in is asked for as.
const PASSWORD: &str = "your password at that server";

/// What `asked` asks the core for, a password read by `entered` where one signs in.
pub(crate) fn wired(asked: Wired, entered: &dyn Fn(&str) -> String) -> Command {
    match asked {
        Wired::Wiring { fill } => super::wiring(fill),
        Wired::MediaServer { action } => media_server(action, entered),
    }
}

/// What `action` asks the core for, a password read by `entered` where one signs in.
fn media_server(action: Option<MediaServerCommand>, entered: &dyn Fn(&str) -> String) -> Command {
    Command::Wiring(Linking::Own(match action {
        None => Owning::Read,
        Some(MediaServerCommand::Connect {
            address,
            household,
            certificate,
            agree_start_over,
            offer,
        }) => Owning::Connect(Connecting {
            agree_start_over,
            ..connecting(address, household, certificate, offer)
        }),
        Some(MediaServerCommand::Address {
            address,
            household,
            certificate,
            offer,
        }) => Owning::Move(connecting(address, household, certificate, offer)),
        Some(MediaServerCommand::LetIn { name }) => Owning::LetIn(name.map(|name| SigningIn {
            name,
            password: entered(PASSWORD),
        })),
        Some(MediaServerCommand::Folder { path }) => Owning::Folder(path),
        Some(MediaServerCommand::Disconnect {
            remove,
            forget,
            agree_start_over,
            offer,
        }) => Owning::Disconnect(Leaving {
            remove,
            forget,
            agree_start_over,
            agreement: offer.filter(|name| !name.trim().is_empty()),
        }),
    }))
}

/// The server at `address`, a blank `offer` answering none.
fn connecting(
    address: String,
    household: Option<String>,
    certificate: Option<String>,
    offer: Option<String>,
) -> Connecting {
    Connecting {
        address,
        household,
        certificate,
        agreement: offer.filter(|name| !name.trim().is_empty()),
        agree_start_over: false,
    }
}

#[cfg(test)]
mod tests;
