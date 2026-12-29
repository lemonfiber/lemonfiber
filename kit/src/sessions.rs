//! The sessions a client holds, by the credential that opened each, the password held
//! only as its digest.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::client::Opened;
use crate::credential::Credential;

type Key = (String, Vec<u8>);

/// The sessions a client holds, by the credential that opened each.
#[derive(Debug, Default)]
pub(crate) struct Sessions {
    held: Mutex<BTreeMap<Key, Opened>>,
    signing_in: tokio::sync::Mutex<()>,
}

impl Sessions {
    /// The one turn to sign in, held until what this answers is dropped.
    pub(crate) async fn signing_in(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.signing_in.lock().await
    }

    pub(crate) fn held(&self, credential: &Credential) -> Option<Opened> {
        self.held.lock().ok()?.get(&filed(credential)).cloned()
    }

    pub(crate) fn keep(&self, credential: &Credential, opened: &Opened) {
        if let Ok(mut held) = self.held.lock() {
            held.clear();
            held.insert(filed(credential), opened.clone());
        }
    }
}

fn filed(credential: &Credential) -> Key {
    let digest = ring::digest::digest(&ring::digest::SHA256, credential.password.as_bytes());
    (credential.username.clone(), digest.as_ref().to_vec())
}
