//! Whether an account opens without a password, as Emby says that it is locked, closed or
//! answered elsewhere.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use adapter_kit_jellyfin::opening::{Locking, Notes};
use lemonfiber_ports::service::{Failure, Opening};
use serde_json::{Map, Value};

use super::super::{Emby, Speaking};
use crate::shape::an_account;

/// When an account was locked after wrong passwords, in its policy: 0 where it is not.
const LOCKED_OUT_AT: &str = "LockedOutDate";

/// How many wrong passwords lock an account, which Emby names in no policy.
const LOCKS_AT: i64 = 10;

/// How often a count a try left changed is put back again until it is.
const SETTLED_EVERY: Duration = Duration::from_secs(5);

impl Locking for Speaking {
    const OWN_PROVIDER: &str = super::OWN_PROVIDER;
    const CLOSED_PROVIDER: Option<&str> = None;

    fn locked(policy: &Map<String, Value>) -> bool {
        let at = policy.get(LOCKED_OUT_AT).and_then(Value::as_i64);
        at.is_some_and(|at| at != 0)
    }

    fn limit(_: &Map<String, Value>) -> Option<i64> {
        Some(LOCKS_AT)
    }
}

impl Emby {
    /// The same, noting beneath `configuration` what a try without a password has to put back.
    #[must_use]
    pub fn trying_beneath(self, configuration: &Path) -> Self {
        Self {
            tried: Some(Notes::beneath(configuration)),
            ..self
        }
    }

    /// Put back the count of wrong passwords a try that was cut off left changed, asking Emby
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
pub(super) async fn told(emby: &Emby, id: &str) -> Result<Opening, Failure> {
    if !an_account(id) {
        return Err(emby.misshapen("an account"));
    }
    let Some(notes) = &emby.tried else {
        return Err(emby
            .endpoint()
            .refused("this adapter has nowhere to note what a try has to put back"));
    };
    emby.server.opens_without_password(id, notes).await
}
