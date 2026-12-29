//! The media server's administrator: the password lemonfiber mints for its first run, and
//! what an earlier run left of it.

use super::super::{unreached, MediaServer, Random, State, ADMIN};
use crate::secret;

/// Where a minted password is recorded before any service is given it, or why it could
/// not be: a service set to a password nothing recorded is one lemonfiber is locked out
/// of, so nothing here sets one this refused.
pub type Keep<'a> = &'a (dyn Fn(&str) -> Result<(), String> + Sync);

/// A connection whose minted password could not be recorded, and so was never set.
fn unkept(why: &str) -> State {
    let detail = format!(
        "the password lemonfiber generated could not be recorded, so it was not set: {why}"
    );
    State::Failed { detail }
}

/// What the runs before this one left of the media server administrator's password.
#[derive(Debug, Clone, Copy, Default)]
pub struct Left<'a> {
    /// The one recorded as in force: a media server was seen to take it.
    pub in_force: Option<&'a str>,
    /// One minted for a first run no media server was seen to finish with it.
    pub pending: Option<&'a str>,
}

/// Why a first run already done leaves the identity for a later run: the media server was
/// not seen to take the password minted for it.
const UNSETTLED: &str = "The media server is set up, and was not seen to take the administrator's \
     password lemonfiber minted for it, which is kept; where another password is in force, a later \
     run completes this once that one is recorded";

/// The first half of making the media server the identity source for the request
/// service: the media server's admin credential.
///
/// The media server has no key to read, so its admin password is one
/// lemonfiber mints, records through `keep`, and only then sets by driving the
/// first-run wizard; a wizard already run by the household leaves its password
/// unknown, so the wiring is skipped rather than reset. One recorded and then not
/// taken is what the next run gives the wizard it finds still waiting, recorded again
/// first, rather than one minted over it. Where none waits, it is given the one in force
/// again: a media server can take its administrator before its wizard is done, and refuse
/// another from then on.
///
/// What `keep` records is never put in place of the password in force: that is done once
/// this answers with it, which is once the server took it.
///
/// Apart from the second half, [`wire_request_identity`], because what the request service
/// is pointed at may need this credential first: the request gate's media server key is
/// minted with it.
///
/// # Errors
///
/// The state the connection rests in where there is no credential to go on with.
pub async fn wire_media_server_admin(
    server: &dyn MediaServer,
    random: &dyn Random,
    left: Left<'_>,
    rehearsing: bool,
    keep: Keep<'_>,
) -> Result<String, State> {
    let completed = match server.startup_completed().await {
        Ok(done) => done,
        Err(failure) => return Err(unreached(&failure)),
    };
    if completed {
        return match (left.in_force, left.pending) {
            (Some(password), _) => Ok(password.to_owned()),
            (None, Some(_)) => Err(State::Skipped {
                reason: UNSETTLED.to_owned(),
            }),
            (None, None) => Err(State::Skipped {
                reason: "The media server was set up outside lemonfiber, so its admin password is unknown; a later run cannot complete this until it is set up through lemonfiber".to_owned(),
            }),
        };
    }
    // A wizard that has not run is an account a real pass would create, with a password
    // it would mint. Reported without minting one, for the reason the torrent client's
    // is: a value made up to describe a rehearsal has to go somewhere afterwards.
    if rehearsing {
        return Err(State::WouldWire {
            yours: None,
            ours: None,
        });
    }
    let Some(password) = left
        .pending
        .or(left.in_force)
        .map(str::to_owned)
        .or_else(|| secret::generate(random))
    else {
        return Err(State::Failed {
            detail: crate::secret::NO_RANDOMNESS_FOR_PASSWORD.to_owned(),
        });
    };
    if left.in_force != Some(password.as_str()) {
        keep(&password).map_err(|why| unkept(&why))?;
    }
    match server.create_admin(ADMIN, &password).await {
        Ok(()) => Ok(password),
        Err(failure) => Err(unreached(&failure)),
    }
}
