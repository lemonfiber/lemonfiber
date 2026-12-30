//! Which accounts open without a password, as trying each once told.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::identity::source;
use serde::{Deserialize, Serialize};

use super::{answers_for_accounts, is_own};
use crate::app::Ctx;
use crate::invitation::{Offers, RECORD};
use crate::plugin::Installed;
use crate::ports::service::{Member, Opening, Untried};

/// The minor of `identity.source` from which it can be asked whether an account opens
/// without a password.
const TRIED_FROM: u32 = 2;

/// Whether the service of `installed` that answers for the accounts can be asked it.
pub(crate) fn is_offered(installed: &Installed) -> bool {
    let answering = installed
        .services
        .iter()
        .find(|one| answers_for_accounts(one));
    answering
        .and_then(|one| {
            lemonfiber_contract::declared_minor(&one.speaks, source::CAPABILITY, source::MAJOR)
        })
        .is_some_and(|minor| minor >= TRIED_FROM)
}

/// What comes of it where the plugin of `installed` offers no such try, said before its older data
/// comes back.
pub(crate) fn untold(installed: &Installed) -> String {
    let plugin = &installed.plugin;
    if super::is_claimed(installed) {
        return format!(
            "The {plugin} plugin does not say where the household's accounts are held. Where that \
             is outside this computer they stay as they are, and otherwise every account that \
             comes back is switched off, but an invitation nobody took up yet"
        );
    }
    format!(
        "The {plugin} plugin cannot tell whether an account has a password, so every account \
         that comes back is switched off, but lemonfiber's own and an invitation nobody took up \
         yet"
    )
}

/// What trying accounts without a password told, by their identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Openings(BTreeMap<String, Opening>);

impl Openings {
    /// Each of `accounts` that is switched on tried once, but lemonfiber's own, which it signs
    /// in with, and one whose invitation nobody took up yet, which a try would mark as seen.
    ///
    /// Where `running`, the version that answers, offers no such try, none of them is told: what
    /// its service reports of a password is not taken for it.
    pub(crate) async fn tried(
        ctx: &Ctx,
        (running, server): (&Installed, &dyn source::Fills),
        accounts: impl Iterator<Item = &Member> + Send,
    ) -> Self {
        let is_offered = is_offered(running);
        let offers: Offers = crate::app::record::beside(ctx, RECORD);
        let mut told = BTreeMap::new();
        for one in accounts {
            let is_invited = !one.claimed && offers.contains_key(&one.id);
            if one.access.disabled || is_own(one) || is_invited {
                continue;
            }
            let tried = if is_offered {
                let tried = server.opens_without_password(&one.id).await;
                tried.map_err(|why| why.to_string())
            } else {
                Err(format!(
                    "the {} plugin cannot try whether an account opens without a password",
                    running.plugin
                ))
            };
            let opening = tried.unwrap_or_else(|why| Opening::Untried {
                because: Untried::Unclear { why },
            });
            told.insert(one.id.clone(), opening);
        }
        Self(told)
    }

    /// Whether the account of `member` was tried, and opened.
    pub(super) fn opened(&self, member: &Member) -> bool {
        self.0.get(&member.id) == Some(&Opening::Opens)
    }

    /// The outside service that answers the sign-in of `member`, where one does.
    pub(super) fn outside(&self, member: &Member) -> Option<&str> {
        match self.0.get(&member.id) {
            Some(Opening::Untried {
                because: Untried::Outside { by },
            }) => Some(by),
            _ => None,
        }
    }

    /// Whether the account of `member` asks for a password, as the service reports it where it
    /// was not tried.
    ///
    /// # Errors
    ///
    /// Why that could not be told.
    pub(super) fn asks(&self, member: &Member) -> Result<bool, &Untried> {
        match self.0.get(&member.id) {
            None => Ok(member.claimed),
            Some(Opening::Asks) => Ok(true),
            Some(Opening::Opens) => Ok(false),
            Some(Opening::Untried { because }) => Err(because),
        }
    }
}

#[cfg(test)]
mod tests;
