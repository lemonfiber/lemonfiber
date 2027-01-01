//! Proving cross-seeding from the tool's own answers: that it answers, that the client and
//! every indexer take their credentials, and that a matched item searched again is linked
//! to the very file it seeds from.

use lemonfiber_contract::capabilities::torrent::crossseed;

use super::{Came, Kept, Proved, kept};
use crate::app::Ctx;
use crate::ports::service::{CredentialTaken, CrossSeeding as _};
use crate::wiring::Filler;

/// Run the proof against `tool` and keep what it came to, clearing halted additions where
/// it saw the client take the tool's credential.
pub(super) async fn prove(ctx: &Ctx, filler: &Filler, tool: Option<&crossseed::Adapter>) {
    let (came_to, taken) = match tool {
        Some(tool) => proved(tool).await,
        None => (
            Came::Unknown {
                why: super::unasked(filler),
            },
            false,
        ),
    };
    let checked = ctx.seconds();
    kept::amend_beside(
        ctx,
        crate::config::paths::CROSS_SEED,
        move |kept: &mut Kept| {
            kept.proved = Some(Proved { checked, came_to });
            if taken {
                kept.halted = None;
            }
        },
    );
}

/// What the proof came to against `tool`, and whether the client took its credential.
async fn proved(tool: &crossseed::Adapter) -> (Came, bool) {
    let unknown = |failure: crate::ports::service::Failure| Came::Unknown {
        why: failure.to_string(),
    };
    match tool.0.ready().await {
        Err(failure) => return (unknown(failure), false),
        Ok(false) => {
            return (
                Came::Unproven {
                    why: "it does not answer ready".to_owned(),
                },
                false,
            );
        }
        Ok(true) => {}
    }
    let credentials = match tool.credentials().await {
        Ok(credentials) => credentials,
        Err(failure) => return (unknown(failure), false),
    };
    let taken = credentials.client == CredentialTaken::Accepted;
    if let CredentialTaken::Refused { why } = &credentials.client {
        let why = format!("the torrent client refuses its credential: {why}");
        return (Came::Unproven { why }, taken);
    }
    if let Some((name, why)) = credentials
        .indexers
        .iter()
        .find_map(|one| match &one.credential {
            CredentialTaken::Refused { why } => Some((&one.name, why)),
            CredentialTaken::Accepted => None,
        })
    {
        let why = format!("the indexer {name} refuses its credential: {why}");
        return (Came::Unproven { why }, taken);
    }
    let came_to = match tool.proved().await {
        Err(failure) => unknown(failure),
        Ok(None) => Came::Unproven {
            why: "it has matched no item yet".to_owned(),
        },
        Ok(Some(proved))
            if proved.link.device == proved.source.device
                && proved.link.inode == proved.source.inode =>
        {
            Came::Working
        }
        Ok(Some(proved)) => Came::Unproven {
            why: format!(
                "the link {} is not the file {} it seeds from",
                proved.link.path, proved.source.path
            ),
        },
    };
    (came_to, taken)
}
