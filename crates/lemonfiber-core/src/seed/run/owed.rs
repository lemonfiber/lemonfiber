//! The media server administrator's password, once the request service was handed it: noted
//! as owed another before it is handed over, and replaced as soon as it has been, whatever
//! became of the sign-in it was handed for.
//!
//! The note is kept with the password, so the write that puts a replacement in force is the
//! one that takes the note away, and a run cut off anywhere between the two leaves it for
//! the next to settle.

use super::Ctx;
use crate::app::credentials::Replacing;
use crate::app::targets::{note_owed, owed_secret, MediaServer};
use crate::seed::{State, Wiring};
use crate::settings::Shown;

/// Note the administrator's password of `server` as owed another, before a request service
/// is handed it.
///
/// # Errors
///
/// The state the sign-in rests in where it could not be noted, so nothing is handed over.
pub(super) fn noted(ctx: &Ctx, server: &MediaServer) -> Result<(), State> {
    note_owed(ctx, &server.setting, Shown::Owed).map_err(|failure| State::Failed {
        detail: format!(
            "that {}'s administrator password is to be replaced could not be written down, so \
             the request service was not signed in with it: {failure}",
            server.name()
        ),
    })
}

/// What an earlier run left owed of `server`'s administrator password, settled: replaced, or
/// said again where the server refused the replacement, which is not made again unasked.
/// Nothing where nothing is owed.
pub(super) async fn settled(ctx: &Ctx, server: &MediaServer) -> Option<Wiring> {
    match owed_secret(ctx, &server.setting)? {
        Shown::Owed => Some(replaced(ctx, server).await),
        Shown::Refused => Some(standing(server, refused(server), by_hand(server))),
    }
}

/// Replace the administrator's password of `server`, and say how that went.
pub(super) async fn replaced(ctx: &Ctx, server: &MediaServer) -> Wiring {
    let (why, remedy) =
        match crate::app::credentials::replace_admin_password(ctx, server, false).await {
            Ok(_) => return Wiring::settled(changed(server), State::Wired),
            Err(Replacing::Refused) => {
                let _ = note_owed(ctx, &server.setting, Shown::Refused);
                (refused(server), by_hand(server))
            }
            Err(Replacing::Unproven(detail) | Replacing::Unkept(detail)) => {
                (detail, rotated_by(server))
            }
        };
    standing(server, why, remedy)
}

/// Whether the password was replaced, by what [`replaced`] said.
pub(super) fn done(wiring: &Wiring) -> bool {
    wiring.state == State::Wired
}

/// A password the request service was handed and that still opens `server`, for `why`.
fn standing(server: &MediaServer, why: String, remedy: String) -> Wiring {
    let mut wiring = Wiring::settled(changed(server), State::Failed { detail: why });
    wiring.escalate(
        format!(
            "The password the request service saw still opens {}.",
            server.name()
        ),
        remedy,
    );
    wiring
}

/// What is said where `server` refused the password lemonfiber holds.
fn refused(server: &MediaServer) -> String {
    format!("{} refused the password lemonfiber holds", server.name())
}

/// What the report calls the change made after the request service was handed the password.
fn changed(server: &MediaServer) -> String {
    format!(
        "{}'s administrator password, changed once the request service was set up",
        server.name()
    )
}

/// What replaces the administrator's password by hand: the rotation for a first-party
/// server standing in for the stack's own, which keeps the stack's names, and the server
/// itself for any other plugin's, whose credentials lemonfiber does not rotate.
fn rotated_by(server: &MediaServer) -> String {
    if server.served.stands_in() {
        format!(
            "Run {}.",
            crate::plugin::rotate_command(crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY)
        )
    } else {
        by_hand(server)
    }
}

/// How the administrator's password is changed in `server` itself, where lemonfiber cannot sign
/// in to change it.
fn by_hand(server: &MediaServer) -> String {
    format!(
        "Change the administrator's password in {} itself, then record it with lemonfiber config \
         set {} <password>.",
        server.name(),
        server.setting
    )
}
