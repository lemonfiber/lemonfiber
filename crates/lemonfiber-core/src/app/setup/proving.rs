//! The answers that are proven before they are kept.
//!
//! Three of the wizard's questions are not merely read back. A data location is
//! tested for hardlinks, because whether imports cost nothing is a property of the
//! volume rather than of what the operator typed. A credential and a Usenet
//! provider are tried against the live service, because a key that does not work
//! is worth finding out now rather than at the first download.
//!
//! Kept apart from the walk for that reason: the walk is "record the answer and move
//! on", and this is "and do not take the answer on trust". The two go wrong
//! differently, and they are read for different reasons.

use std::path::{Path, PathBuf};

use crate::error::Problem;
use crate::model::StorageFinding;
use crate::platform::Environment;
use crate::ports::filesystem::{FileSystem, FsKind};
use crate::storage::{self, Linked};
use crate::validate::{pasted, refused, Credential, Validation, Validator};
use crate::wizard::{Answer, Indexer, Provider};

/// What proving an answer came to: the credential's live test, or the data location's.
#[derive(Debug, Default)]
pub(super) struct Proof {
    /// What the service said of the credential given.
    pub(super) credential: Option<Validation>,
    /// What testing the data location given found.
    pub(super) storage: Option<StorageFinding>,
}

/// The answer as setup may record it, and what proving it came to.
///
/// A credential is trimmed, so the value tested is the value stored, and tested against
/// its live service. One the service did not accept is refused, so nothing of it is
/// kept. A data location is tested for hardlinks, and kept whatever the test found.
///
/// # Errors
///
/// The refusal of a credential its service refused or that nothing answered for.
pub(super) async fn proven(
    environment: Environment,
    validator: &dyn Validator,
    filesystem: &dyn FileSystem,
    answer: Answer,
) -> Result<(Answer, Proof), Box<Problem>> {
    match answer {
        Answer::Credentials(Some(indexer)) => {
            let (url, key) = (pasted(&indexer.url), pasted(&indexer.key));
            let credential = Credential::Indexer {
                url: url.clone(),
                key: key.clone(),
            };
            let came_to = accepted(&credential, validator.validate(&credential).await)?;
            Ok((
                Answer::Credentials(Some(Indexer {
                    url,
                    key,
                    validated: true,
                })),
                Proof {
                    credential: Some(came_to),
                    storage: None,
                },
            ))
        }
        Answer::Provider(Some(provider)) => {
            let provider = Provider {
                host: pasted(&provider.host),
                user: pasted(&provider.user),
                pass: pasted(&provider.pass),
                ..provider
            };
            let credential = Credential::Usenet {
                host: provider.host.clone(),
                port: provider.port,
                secure: provider.tls,
                user: provider.user.clone(),
                pass: provider.pass.clone(),
            };
            let came_to = accepted(&credential, validator.validate(&credential).await)?;
            Ok((
                Answer::Provider(Some(Provider {
                    validated: true,
                    ..provider
                })),
                Proof {
                    credential: Some(came_to),
                    storage: None,
                },
            ))
        }
        Answer::DataLocation(chosen) => {
            let found = assessed(environment, filesystem, &chosen).await;
            Ok((
                Answer::DataLocation(chosen),
                Proof {
                    credential: None,
                    storage: Some(found),
                },
            ))
        }
        other => Ok((other, Proof::default())),
    }
}

/// What proving `credential` came to, where its service accepted it.
fn accepted(credential: &Credential, came_to: Validation) -> Result<Validation, Box<Problem>> {
    let came_to = came_to.withheld();
    match refused(credential, &came_to) {
        Some(refusal) => Err(Box::new(refusal)),
        None => Ok(came_to),
    }
}

/// Test a location for hardlinks — empirically, never inferred from its name.
///
/// The location itself is not created here: nothing setup does before the
/// operator confirms the plan touches disk beyond the resumable progress file, so
/// where the chosen path does not exist yet its filesystem is tested through the
/// deepest parent that does. That parent's answer is only a proxy — a separate
/// drive mounted there later could differ — so a result read off a parent is
/// carried back as such rather than dressed up as the chosen path's own. A place
/// with no reachable parent cannot be tested at all, and says so.
pub(super) async fn assessed(
    environment: Environment,
    filesystem: &dyn FileSystem,
    chosen: &Path,
) -> StorageFinding {
    let Some((base, exact)) = nearest_existing(filesystem, chosen).await else {
        return StorageFinding::Untested {
            reason: "it could not be reached, and neither could any parent of it".to_owned(),
        };
    };
    if environment.crosses_into_windows(&base) {
        return StorageFinding::CopyOnly {
            limitation: FsKind::Wsl.limitation().map(str::to_owned),
        };
    }
    let inferred_from = (!exact).then(|| base.clone());

    match storage::test_link(filesystem, &base).await {
        Linked::Yes { .. } => StorageFinding::Links { inferred_from },
        Linked::No => {
            let facts = filesystem.describe(&base).await;
            StorageFinding::CopyOnly {
                limitation: facts.kind.limitation().map(str::to_owned),
            }
        }
        Linked::Unwritable { message } => StorageFinding::Untested { reason: message },
        Linked::Unconfirmed => StorageFinding::Untested {
            reason: "a hardlink was made but could not be confirmed to point at one file"
                .to_owned(),
        },
    }
}

/// The deepest ancestor of `path` already on disk, resolved through any symlinks,
/// and whether it is `path` itself — or nothing where not even the root of it can
/// be reached.
pub(crate) async fn nearest_existing(
    filesystem: &dyn FileSystem,
    path: &Path,
) -> Option<(PathBuf, bool)> {
    let mut exact = true;
    for ancestor in path.ancestors() {
        if let Ok(real) = filesystem.canonicalize(ancestor).await {
            return Some((real, exact));
        }
        exact = false;
    }
    None
}

#[cfg(test)]
mod tests;
