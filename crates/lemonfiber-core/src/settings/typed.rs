//! The credentials that stand in the environment file and are not used from it, and what is said
//! of them: never a value, nor anything that tells of one.

use crate::app::Ctx;
use crate::config::paths::SECRETS;
use crate::config::store::{self, Failure};
use crate::platform::HOST_OS;

use super::Secrets;

/// How the secret store stands to a line of the environment file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stored {
    /// It holds none under that name.
    Nothing,
    /// It holds the same value.
    TheSame,
    /// It holds another value.
    Another,
    /// It cannot be read.
    Unread,
}

impl Stored {
    /// What is in force for a line that stands so.
    const fn in_force(self) -> &'static str {
        match self {
            Self::Nothing => "none is in force",
            Self::TheSame => "the stored one, which is the same, is in force",
            Self::Another => "the stored one, which differs, is in force",
            Self::Unread => "the secret store cannot be read, so none is in force",
        }
    }
}

/// The key of every credential the environment file holds, with how the secret store stands
/// to it.
pub(crate) fn left_in(ctx: &Ctx) -> Vec<(String, Stored)> {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return Vec::new();
    };
    let file = store::read(env).unwrap_or_default();
    let kept = Secrets::at(&env.with_file_name(SECRETS));
    super::filing::credentials_in(&file)
        .into_iter()
        .map(|(key, name, value)| {
            let stored = match &kept {
                Err(_) => Stored::Unread,
                Ok(kept) => match kept.value(&name) {
                    None => Stored::Nothing,
                    Some(held) if held == value => Stored::TheSame,
                    Some(_) => Stored::Another,
                },
            };
            (key, stored)
        })
        .collect()
}

/// Each of `left` with what is in force for it.
pub(crate) fn listed(left: &[(String, Stored)]) -> String {
    left.iter()
        .map(|(key, stored)| format!("{key} ({})", stored.in_force()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What is said where `failure` kept `left` from being moved to the secret store.
pub(super) fn unmoved(left: &[(String, Stored)], failure: &Failure) -> String {
    let named = if left.is_empty() {
        String::new()
    } else {
        format!(": {}", listed(left))
    };
    format!(
        "the credentials in the settings file could not be moved to lemonfiber's secret store, \
         and are not used from the file{named}. {failure}. The next command tries again"
    )
}

/// What is said of each line that differs from what the secret store holds and that nobody was
/// told of yet. A rehearsal says it and notes nothing.
pub(super) fn untold(ctx: &Ctx) -> Vec<String> {
    let differing: Vec<String> = left_in(ctx)
        .into_iter()
        .filter(|(_, stored)| *stored == Stored::Another)
        .map(|(key, _)| key)
        .collect();
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return Vec::new();
    };
    let secrets = env.with_file_name(SECRETS);
    if differing.is_empty() && !Secrets::at(&secrets).is_ok_and(|kept| kept.has_told()) {
        return Vec::new();
    }
    let file = store::read(env).unwrap_or_default();
    let held: Vec<(String, String, &str)> = super::filing::credentials_in(&file)
        .into_iter()
        .filter(|(key, _, _)| differing.contains(key))
        .collect();
    let lines: Vec<(&str, &str)> = held
        .iter()
        .map(|(_, name, value)| (name.as_str(), *value))
        .collect();
    let new = if ctx.dry_run {
        None
    } else {
        super::secrets::told(&secrets, &lines, ctx.seams.random.as_ref()).ok()
    };
    held.iter()
        .filter(|(_, name, _)| new.as_ref().is_none_or(|new| new.contains(name)))
        .map(|(key, _, _)| {
            format!(
                "{}. To use the one in the file, run {} and enter it when it asks, and the line \
                 goes. To keep the stored one, delete the line",
                differs(key),
                taking(key)
            )
        })
        .collect()
}

/// That the line for `key` differs from what is stored, and which of the two is in force.
pub(crate) fn differs(key: &str) -> String {
    format!(
        "{key} in the settings file differs from the one in lemonfiber's secret store, and the \
         stored one is in force"
    )
}

/// The command that asks for a new value for `key` without showing it.
pub(crate) fn taking(key: &str) -> String {
    format!(
        "lemonfiber config set {}",
        crate::shell::typed(key, HOST_OS)
    )
}
