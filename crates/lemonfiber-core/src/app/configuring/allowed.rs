//! Which settings may be changed by name, and to what.
//!
//! A setting changed here is handed to Compose with the rest of the file, and some of
//! them reach the host: where the containers' data is mounted from, which user they run
//! as, which ports standing beside an existing setup moved the services to. So a change
//! is refused before it is weighed where nothing reads a setting by that name — a name
//! nobody reads is a name only Compose or the engine would act on — and where a setting
//! that reaches the host would hand the containers the machine rather than a directory of
//! their own.

use crate::config::{
    BESIDE_KEY, DATA_ROOT_KEY, INDEXER_PROTOCOL_KEY, OVERLAY_KEY, PGID_KEY, PUID_KEY, Protocols,
    SETTINGS, ZONE_KEY, env::EnvFile,
};
use crate::ports::service::IndexerProtocol;
use crate::stack::Source;

use super::Ctx;

/// The file a stack on disk declares the settings it reads in.
const SETTINGS_FILE: &str = ".env.example";

/// Why `key` may not be set to `value`, where it may not.
pub(super) async fn refusal(ctx: &Ctx, held: &EnvFile, key: &str, value: &str) -> Option<String> {
    if key == OVERLAY_KEY {
        return Some(retired(ctx));
    }
    if !known(ctx, held, key).await {
        return Some(format!(
            "neither lemonfiber nor the stack reads a setting called {key}, so it is not written"
        ));
    }
    if value.is_empty() {
        return None;
    }
    match key {
        DATA_ROOT_KEY => super::data_root::refusal(ctx, value).await,
        PUID_KEY | PGID_KEY => identity(key, value),
        ZONE_KEY => crate::zone::Zone::read(value).err(),
        BESIDE_KEY => beside(value),
        INDEXER_PROTOCOL_KEY => indexer_protocol(held, value),
        _ => crate::config::resending::refusal(key, value)
            .or_else(|| crate::config::healing::refusal(key, value))
            .or_else(|| crate::config::polling::refusal(key, value)),
    }
}

/// Whether anything reads `key`: lemonfiber itself, the stack's own declaration of what
/// it reads, or the file or the secret store already, where seeding or a plugin put it, a
/// credential also where only its replacement is held.
///
/// The stack's declaration is read only where none of the others answers.
async fn known(ctx: &Ctx, held: &EnvFile, key: &str) -> bool {
    SETTINGS.contains(&key)
        || held.get(key).is_some()
        || [
            key.to_owned(),
            crate::app::credentials::pending::pending(key),
        ]
        .iter()
        .filter_map(|key| crate::settings::legacy::held_as(key))
        .any(|name| crate::app::targets::stored_secret(ctx, &name).is_some())
        || declared(ctx.stack).await.iter().any(|one| one == key)
}

/// Every setting the stack declares it reads: the embedded stack's are the names
/// something it runs reads, and a stack on disk declares its own in its `.env.example`.
async fn declared(stack: Source) -> Vec<String> {
    let path = match stack {
        Source::Embedded(_) => {
            return crate::settings::read_by_the_stack()
                .map(str::to_owned)
                .collect();
        }
        Source::External(path) => path,
    };
    tokio::fs::read_to_string(path.join(SETTINGS_FILE))
        .await
        .map(|text| {
            EnvFile::parse(&text)
                .keys()
                .into_iter()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Why `value` will not do as the user or group the services run as: it is not a number,
/// or it is root's.
fn identity(key: &str, value: &str) -> Option<String> {
    match value.parse::<u32>() {
        Ok(id) if id != 0 => None,
        _ => Some(format!(
            "{key} has to be the number of an ordinary user or group: 0 is root, and the \
             services would run with root's rights over everything they are given"
        )),
    }
}

/// Why the retired overlay key is not written: the overlay has one place.
fn retired(ctx: &Ctx) -> String {
    let at = ctx.settings.env_file.as_deref().map_or_else(
        || crate::overlay::FILE.to_owned(),
        |env| crate::overlay::at(env).display().to_string(),
    );
    format!(
        "{OVERLAY_KEY} is not read: the overlay is the one file {at}, and no setting \
         names another"
    )
}

/// Why `value` will not do as where standing beside moved each service: one of the moves
/// is not written `service:from=to`.
fn beside(value: &str) -> Option<String> {
    crate::app::beside::read(value).is_none().then(|| {
        format!(
            "{value} cannot be read as where each service listens instead: each is written \
             service:from=to, separated by commas"
        )
    })
}

/// Why `value` will not do as the protocol the operator's indexer serves: it names
/// neither, or the stack downloads over one protocol alone and it names the other.
fn indexer_protocol(held: &EnvFile, value: &str) -> Option<String> {
    let Some(named) = IndexerProtocol::named(value) else {
        return Some(format!(
            "{INDEXER_PROTOCOL_KEY} is torrent or usenet, and {value:?} is neither"
        ));
    };
    Protocols::from_env(held)
        .indexer_protocol(None)
        .filter(|only| *only != named)
        .map(|only| {
            format!(
                "this stack downloads over {} alone, so its indexer is a {} one and \
                 {INDEXER_PROTOCOL_KEY} cannot name {}",
                only.as_str(),
                only.as_str(),
                named.as_str()
            )
        })
}

#[cfg(test)]
mod tests;
