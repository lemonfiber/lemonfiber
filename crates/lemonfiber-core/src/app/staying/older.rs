//! Whose older password works again once older data of the household comes back: what the service
//! that holds the accounts says of the passwords changed since that data was copied. It is asked
//! before that data comes back, since its record of them goes with the data it has now.

use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use super::is_own;
use crate::app::putting_back::Noted;
use crate::app::Ctx;
use crate::instant::Instant;
use crate::ports::service::Member;

/// What the service said of the passwords changed since the older data was copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Changes {
    /// It did not say, or not whose they were.
    Untold,
    /// It said whose.
    Told {
        /// Each account, by identity.
        whose: Vec<String>,
        /// Whether its record reaches back to when that data was copied, so nobody else's was.
        is_whole: bool,
    },
}

/// Whose older password works again, and what could not be told of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Older<'a> {
    /// Each account it opens again.
    pub(crate) whose: Vec<&'a Member>,
    /// Why there may be more, or why nobody can be named, where either is so.
    pub(crate) untold: Option<String>,
}

impl Changes {
    /// What the service of `manifest` that holds the accounts says of the passwords changed since
    /// its data was `copied`, that very second counting as since.
    pub(crate) async fn asked(ctx: &Ctx, manifest: &Manifest, copied: Instant) -> Self {
        let Some(server) = crate::app::targets::identity(ctx, manifest).await else {
            return Self::Untold;
        };
        let Ok(said) = server.passwords_changed(copied.earlier(1)).await else {
            return Self::Untold;
        };
        let since = said.changed.into_iter();
        let since = since.filter(|one| one.at.is_none_or(|at| at >= copied));
        Self::Told {
            whose: since.map(|one| one.member).collect(),
            is_whole: said.reaches_back,
        }
    }

    /// Whose older password works again among `back`, the accounts of `plugin` that came back
    /// switched on: never of lemonfiber's own, whose password is the one held for it.
    pub(crate) fn among<'a>(
        &self,
        back: impl IntoIterator<Item = &'a Member>,
        plugin: &str,
    ) -> Older<'a> {
        let Self::Told { whose, is_whole } = self else {
            return Older {
                whose: Vec::new(),
                untold: Some(unnamed(plugin)),
            };
        };
        let is_changed = |one: &&Member| !is_own(one) && one.claimed && whose.contains(&one.id);
        Older {
            whose: back.into_iter().filter(is_changed).collect(),
            untold: (!is_whole).then(|| {
                format!(
                    "{plugin}'s record of changed passwords begins after that data was copied, so \
                     there may be more people whose older password works again"
                )
            }),
        }
    }
}

/// Why nobody of `plugin` can be named.
fn unnamed(plugin: &str) -> String {
    format!(
        "{plugin} did not say whose password was changed since that data was copied, so nobody can \
         be named whose older password works again"
    )
}

/// What is said of `member`, whose older password opens their account in `plugin` again since
/// `came` brought the older data back.
pub(crate) fn opens_again(member: &Member, plugin: &str, came: &str) -> Noted {
    let name = &member.name;
    Noted {
        target: name.clone(),
        because: format!(
            "they changed their password since that data was copied, so when {came}, the older one \
             opens their account in {plugin} again and the one they have now does not. Where the \
             older one must not count, run lemonfiber reissue {name}, and they choose a new one"
        ),
    }
}

#[cfg(test)]
mod tests;
