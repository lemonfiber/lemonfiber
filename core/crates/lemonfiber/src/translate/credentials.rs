use lemonfiber::cli::{Granting, RawCredentials};
use lemonfiber_core::app::{Asking, Command};

/// What is being asked about the credentials this stack holds.
///
/// Naming nothing is the reading. Naming one to reveal or one to rotate is an act on
/// a line of that reading, and the two cannot arrive together — the command line
/// refuses the pair, so there is no order of precedence here to get wrong. Revoking a
/// grant is an act on one of the grants the reading lists, and granting one an act on a
/// credential it lists as waiting.
///
/// The confirmation belongs to the reveal and to nothing else. Carried through
/// rather than acted on here, because what an unconfirmed reveal answers with is a
/// warning that has to be written once, where the value would otherwise be.
pub(crate) fn credentials(asked: RawCredentials) -> Command {
    match asked.grant {
        Some(Granting::Revoke {
            plugin,
            credential,
            offer,
        }) => {
            return Command::Credentials(Asking::Revoke {
                plugin,
                credential,
                agreement: offer,
            });
        }
        Some(Granting::Grant {
            plugin,
            credential,
            offer,
        }) => {
            return Command::Credentials(Asking::Grant {
                plugin,
                credential,
                agreement: offer,
            });
        }
        None => {}
    }
    Command::Credentials(match (asked.reveal, asked.rotate) {
        (Some(credential), _) => Asking::Reveal {
            credential,
            confirmed: asked.confirm,
        },
        (None, Some(credential)) => Asking::Rotate {
            credential,
            agreement: asked.offer,
        },
        (None, None) => Asking::Read,
    })
}
