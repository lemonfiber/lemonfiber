//! The keys the stack's own services hold on the media server, each filed under the name
//! of the service that holds it, so an operator reading the server's own key list can
//! tell whose each one is.

use crate::ports::service::{AppKeys, Failure};

/// The name lemonfiber itself would file a key under. Nothing in the stack holds one.
pub const OURS: &str = "lemonfiber";

/// The name the decline service's key is filed under.
pub const DECLINE_APP: &str = "lemonfiber-decline";

/// The name the request gate's key is filed under.
pub const GATE_APP: &str = "lemonfiber-request-gate";

/// Every name the core mints a key under.
pub const MINTED_FOR: &[&str] = &[DECLINE_APP, GATE_APP];

/// Whether `name` is one lemonfiber files keys under, its own or one of its services':
/// every such name starts with [`OURS`], whatever its case. A name somebody else answers
/// is never taken to mean one of these, so keys lemonfiber holds are never revoked on
/// another's word.
#[must_use]
pub fn is_ours(name: &str) -> bool {
    name.trim().to_ascii_lowercase().starts_with(OURS)
}

/// `why` a new key nobody is to hold is taken back, with what revoking it came to: where the
/// server did not, that it opens the server still, and what revokes it.
pub(crate) async fn withdrawn(keys: &dyn AppKeys, key: &str, why: &str) -> String {
    match keys.revoke(key).await {
        Ok(()) => format!("{why}, so it was revoked again"),
        Err(failure) => format!(
            "{why}, and it could not be revoked again: {failure}. It opens the media server \
             until lemonfiber seed revokes it"
        ),
    }
}

/// What is said of a key the media server did not revoke.
pub(crate) const OPEN: &str = "opens the media server still";

/// Revoke each of `keys`, one the server refuses keeping none after it from being asked: how
/// many it did not revoke, why and what revokes them, where it left any.
pub(crate) async fn unrevoked<'a>(
    client: &dyn AppKeys,
    keys: impl IntoIterator<Item = &'a String>,
) -> Option<String> {
    let mut asked = 0_usize;
    let mut left: Vec<Failure> = Vec::new();
    for key in keys {
        asked += 1;
        left.extend(client.revoke(key).await.err());
    }
    let failure = left.first()?;
    Some(format!(
        "{} of the {asked} keys to take away could not be revoked, and each such key {OPEN}: \
         {failure}. Run lemonfiber seed, which revokes what nothing holds",
        left.len()
    ))
}

/// Revoke the key filed under lemonfiber's own name, where there is one, and answer
/// whether there was.
///
/// No part of the stack reads one: the dashboard is published to the household network,
/// which is not somewhere a key that administers the server is kept. A key on the server
/// is a credential nothing needs, so it is taken off rather than left valid.
///
/// # Errors
///
/// Returns [`Failure`] where the server is unreachable, answers its key list unreadably,
/// or refuses the revocation.
pub async fn revoke_ours(keys: &dyn AppKeys) -> Result<bool, Failure> {
    let Some(ours) = keys.filed_as(OURS).await?.into_iter().next() else {
        return Ok(false);
    };
    keys.revoke(&ours).await?;
    Ok(true)
}
