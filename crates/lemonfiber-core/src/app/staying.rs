//! Who was in the household before older data of it comes back, and who of that data was not:
//! what the service holding the accounts said while it still ran, and whoever lemonfiber
//! noted as removed.

use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use super::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;
use crate::ports::service::Member;

/// Who was in the household before older data of it comes back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Staying {
    /// Everybody in it, where the service that holds the accounts said.
    pub(crate) now: Option<Vec<Member>>,
    /// Everybody noted as removed since that data was copied, by identity.
    pub(crate) removed: Vec<String>,
}

/// What somebody of the older data was before it came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Out {
    /// Removed by lemonfiber.
    Removed,
    /// Not in the household, and nothing says why.
    Gone,
    /// In it, with their account switched off.
    Off,
}

impl Staying {
    /// Who is in the household as the service holding the accounts says now, `removed` being
    /// noted as removed: an answer naming nobody who administers that service is none.
    pub(crate) async fn asked(ctx: &Ctx, manifest: &Manifest, removed: Vec<String>) -> Self {
        let now = household(ctx, manifest)
            .await
            .map(|(_, all)| all)
            .filter(|all| all.iter().any(|one| one.access.administrator));
        Self { now, removed }
    }

    /// Why `member` of the older data does not belong in the household, where they do not:
    /// never the account lemonfiber signs in with, nor one the older data holds switched off.
    pub(crate) fn out(&self, member: &Member) -> Option<Out> {
        if member.access.administrator && member.name.eq_ignore_ascii_case(MEDIA_SERVER_ADMIN_USER)
        {
            return None;
        }
        let now = self.now.as_ref().map(|all| {
            let found = all.iter().find(|one| one.id == member.id);
            found.map(|one| one.access.disabled)
        });
        match now {
            Some(Some(true)) if !member.access.disabled => Some(Out::Off),
            Some(Some(_)) => None,
            _ if self.removed.contains(&member.id) => Some(Out::Removed),
            Some(None) if !member.access.disabled => Some(Out::Gone),
            _ => None,
        }
    }

    /// Whether nothing tells anybody of the older data apart from the household.
    pub(crate) const fn tells_nobody_apart(&self) -> bool {
        self.now.is_none() && self.removed.is_empty()
    }
}

/// The service that holds the accounts, with who it holds, where it answers now.
pub(crate) async fn household(
    ctx: &Ctx,
    manifest: &Manifest,
) -> Option<(Arc<dyn source::Fills>, Vec<Member>)> {
    let server = super::targets::identity(ctx, manifest).await?;
    let all = server.household().await.ok()?;
    Some((server, all))
}

#[cfg(test)]
mod tests;
