//! Whether an account opens without a password, as Jellyfin says that it is locked, closed or
//! answered elsewhere.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use adapter_kit_jellyfin::opening::{limit_named, off_at_its_limit, Locking, Notes};
use lemonfiber_ports::service::{Failure, Opening};
use serde_json::{Map, Value};

use super::super::{Jellyfin, Speaking};
use crate::shape::an_id;

/// The id of the provider that refuses every password.
pub(super) const CLOSED_PROVIDER: &str =
    "Jellyfin.Server.Implementations.Users.InvalidAuthProvider";

/// How often a count a try left changed is put back again until it is.
const SETTLED_EVERY: Duration = Duration::from_secs(5);

impl Locking for Speaking {
    const OWN_PROVIDER: &str = super::OWN_PROVIDER;
    const CLOSED_PROVIDER: Option<&str> = Some(CLOSED_PROVIDER);

    fn locked(policy: &Map<String, Value>) -> bool {
        off_at_its_limit(policy)
    }

    fn limit(policy: &Map<String, Value>) -> Option<i64> {
        limit_named(policy)
    }
}

impl Jellyfin {
    /// The same, noting beneath `configuration` what a try without a password has to put back.
    #[must_use]
    pub fn trying_beneath(self, configuration: &Path) -> Self {
        Self {
            tried: Some(Notes::beneath(configuration)),
            ..self
        }
    }

    /// Put back the count of wrong passwords a try that was cut off left changed, asking Jellyfin
    /// again until it is.
    pub async fn settling(self: Arc<Self>) {
        if let Some(notes) = &self.tried {
            self.server.settling(notes, SETTLED_EVERY).await;
        }
    }

    /// Let a note of a try on the account `id` go, before its count is put at none.
    pub(super) fn untried(&self, id: &str) -> Result<(), Failure> {
        let forgotten = self.tried.as_ref().map_or(Ok(()), |notes| notes.forget(id));
        forgotten.map_err(|why| self.endpoint().refused(&why))
    }
}

/// Whether the account `id` opens without a password, told by signing in to it once.
pub(super) async fn told(jellyfin: &Jellyfin, id: &str) -> Result<Opening, Failure> {
    if !an_id(id) {
        return Err(jellyfin.misshapen("an account"));
    }
    let Some(notes) = &jellyfin.tried else {
        return Err(jellyfin
            .endpoint()
            .refused("this adapter has nowhere to note what a try has to put back"));
    };
    jellyfin.server.opens_without_password(id, notes).await
}
