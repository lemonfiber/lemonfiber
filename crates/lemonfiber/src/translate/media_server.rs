//! What was asked about a media server the operator runs themselves.

use lemonfiber_core::app::{Command, Connecting, Linking, Owning, SigningIn};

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
            offer,
        }) => Owning::Connect(Connecting {
            address,
            household,
            certificate,
            agreement: offer.filter(|name| !name.trim().is_empty()),
        }),
        Some(MediaServerCommand::LetIn { name }) => Owning::LetIn(name.map(|name| SigningIn {
            name,
            password: entered(PASSWORD),
        })),
        Some(MediaServerCommand::Disconnect) => Owning::Disconnect,
    }))
}

#[cfg(test)]
mod tests;
