//! Moving a credential out of the environment file into the secret store, where every
//! credential is held.

use std::path::Path;

use crate::app::Ctx;
use crate::config::env::EnvFile;
use crate::config::paths::{JOURNAL, SECRETS};
use crate::config::store::{self, Failure};
use crate::instant::Instant;
use crate::journal::{Change, Kind};

use super::legacy;
use super::secrets::Keeping;
use super::{Secrets, Source};

/// Record which of two services of one kind keeps the plain name for its credentials, file
/// every credential the environment file holds, and say what could not be done yet and which
/// lines of that file are not in force.
pub async fn everything(ctx: &Ctx) {
    if let Err(failure) = super::numbering::numbered(ctx) {
        ctx.narrator
            .say(&format!(
                "which of two services of one kind keeps the plain name for its passwords and \
                 keys could not be recorded yet: {failure}"
            ))
            .await;
    }
    if let Err(failure) = credentials(ctx) {
        ctx.narrator
            .say(&super::typed::unmoved(
                &super::typed::left_in(ctx),
                &failure,
            ))
            .await;
    }
    let mut unused = super::typed::untold(ctx);
    unused.extend(super::passed_over::untold(ctx));
    for said in unused {
        ctx.narrator.say(&said).await;
    }
}

/// File every credential the environment file holds and the secret store does not into that
/// store, under the name the store holds it as, journalled by its keyed fingerprint, and take
/// every line that says what the store holds out of the file. A line that differs from what the
/// store holds stays as it is.
///
/// Asked on every run, so a credential somebody writes into the file is filed whenever they do,
/// and the file is never read for one.
pub(crate) fn credentials(ctx: &Ctx) -> Result<(), Failure> {
    if ctx.dry_run {
        return Ok(());
    }
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return Ok(());
    };
    let file = store::read(env)?;
    let held = credentials_in(&file);
    if held.is_empty() {
        return Ok(());
    }
    let secrets = env.with_file_name(SECRETS);
    let store = Secrets::at(&secrets)?;
    if held.iter().all(|(_, name, _)| store.value(name).is_some()) {
        return taken_out(env, &secrets, &held);
    }
    let journal = env.with_file_name(JOURNAL);
    let (at, stamp) = (ctx.seconds(), ctx.stamp());
    let keeping: Vec<Keeping<'_>> = held
        .iter()
        .map(|(key, name, value)| Keeping {
            name,
            value,
            from: legacy::source_of(key),
            at,
        })
        .collect();
    let random = ctx.seams.random.as_ref();
    super::secrets::filed(&secrets, &keeping, random, &|absent| {
        let changes: Vec<Change> = absent
            .iter()
            .map(|(one, current)| {
                let key = held
                    .iter()
                    .find(|(_, name, _)| name == one.name)
                    .map(|(key, _, _)| key.clone());
                filed_secret(one, current.clone(), key, stamp)
            })
            .collect();
        crate::app::recover::journalled(&journal, &changes)
    })?;
    taken_out(env, &secrets, &held)
}

/// Take each of `held` out of the environment file at `env` where the store at `secrets` holds
/// that very value.
fn taken_out(env: &Path, secrets: &Path, held: &[(String, String, &str)]) -> Result<(), Failure> {
    let store = Secrets::at(secrets)?;
    for (key, name, value) in held {
        if store.value(name) == Some(*value) {
            super::legacy::settled(env, key, value)?;
        }
    }
    Ok(())
}

/// Every credential `file` holds, as the key it is written under, the name the secret
/// store holds it as and its value.
pub(super) fn credentials_in(file: &EnvFile) -> Vec<(String, String, &str)> {
    file.keys()
        .into_iter()
        .filter_map(|key| {
            let value = file.get(key).filter(|value| !value.is_empty())?;
            Some((key.to_owned(), legacy::held_as(key)?, value))
        })
        .collect()
}

/// Every credential filing would keep, read from the environment file as it stands: the name
/// the secret store would hold it as, its value and where it came from.
pub(crate) fn waiting(ctx: &Ctx) -> Vec<(String, String, Source)> {
    let file = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|env| store::read(env).ok())
        .unwrap_or_default();
    credentials_in(&file)
        .into_iter()
        .map(|(key, name, value)| (name, value.to_owned(), legacy::source_of(&key)))
        .collect()
}

fn filed_secret(
    one: &Keeping<'_>,
    current: Option<String>,
    key: Option<String>,
    stamp: Instant,
) -> Change {
    Change {
        at: stamp,
        operation: super::OPERATION.to_owned(),
        target: one.name.to_owned(),
        kind: Kind::Secret {
            name: one.name.to_owned(),
            from: one.from.as_str().to_owned(),
            previous: None,
            current,
            filed: key,
        },
    }
}
