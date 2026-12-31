//! The keys lemonfiber makes on a media server it does not run.
//!
//! A key administers the whole server, and somebody else's may be filed under any name, a
//! name lemonfiber files its own under among them. So a key is lemonfiber's by its SHA-256
//! alone, written down as the server answers it: one that is not written down is not read
//! as lemonfiber's, and never revoked. Each is filed under a name ending in this stack's
//! mark. Nothing here keeps a key itself.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::client::Judged;
use serde::{Deserialize, Serialize};

use super::{begin, posted, settle, Ledger, MISREAD};
use crate::ports::digest::sha256;
use crate::ports::service::Dated;

/// Said of a key lemonfiber did not write down as one it made.
const NOT_OURS: &str = "lemonfiber did not make this key, so it is left as it is";

/// Said where keys are filed under a name of lemonfiber's that it did not all make.
const NOT_ALL_OURS: &str = "keys lemonfiber did not make are filed under a name of its own there, \
                            so it cannot say when its own were used";

/// One key lemonfiber made there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Made {
    /// The name it is filed under there.
    pub(crate) app: String,
    /// Its SHA-256.
    pub(crate) sha256: String,
}

impl Ledger<'_> {
    /// What an act on a key posts, asked by the name lemonfiber files it under.
    pub(super) fn asking_of_a_key(&self, call: Judged<'_>) -> Result<Option<String>, String> {
        if call.operation == "revoke" {
            let asked: serve::revoke::Asked = posted(call.asked)?;
            let made = self.made()?;
            let ours = made.keys.iter().any(|one| one.sha256 == sha256(&asked.key));
            return if ours {
                Ok(None)
            } else {
                Err(NOT_OURS.to_owned())
            };
        }
        let app = self.marked(call.asked)?;
        if call.operation == "mint" {
            self.change(&|connected| begin(&mut connected.minting, &app))?;
        }
        serde_json::to_string(&serve::mint::Asked { app })
            .map(Some)
            .map_err(|_| MISREAD.to_owned())
    }

    /// What the answer of an act on a key says, of the keys lemonfiber made alone.
    pub(super) fn answering_of_a_key(
        &self,
        call: Judged<'_>,
        answer: &str,
    ) -> Result<Option<String>, String> {
        match call.operation {
            "mint" => {
                let app = self.marked(call.asked)?;
                let key: String = posted(answer)?;
                self.change(&|connected| {
                    settle(&mut connected.minting, &app);
                    connected.keys.push(Made {
                        app: app.clone(),
                        sha256: sha256(&key),
                    });
                })?;
                Ok(None)
            }
            "revoke" => {
                let asked: serve::revoke::Asked = posted(call.asked)?;
                let gone = sha256(&asked.key);
                self.change(&|connected| connected.keys.retain(|one| one.sha256 != gone))?;
                Ok(None)
            }
            "filed_as" => {
                let made = self.made()?;
                let mut filed: Vec<String> = posted(answer)?;
                filed.retain(|key| made.keys.iter().any(|one| one.sha256 == sha256(key)));
                serde_json::to_string(&filed)
                    .map(Some)
                    .map_err(|_| MISREAD.to_owned())
            }
            "dated" => {
                let app = self.marked(call.asked)?;
                let made = self.made()?;
                let ours = made.keys.iter().filter(|one| one.app == app).count();
                let dated: Vec<Dated> = posted(answer)?;
                if dated.len() > ours {
                    return Err(NOT_ALL_OURS.to_owned());
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Forget that a key was begun, its ask never having reached the server.
    pub(super) fn unminted(&self, call: Judged<'_>) -> Result<(), String> {
        let app = self.marked(call.asked)?;
        self.change(&|connected| settle(&mut connected.minting, &app))
    }

    /// The name lemonfiber files the key `asked` names under there.
    fn marked(&self, asked: &str) -> Result<String, String> {
        let asked: serve::mint::Asked = posted(asked)?;
        Ok(filed_as(&asked.app, &self.mark))
    }
}

/// The name a key for `app` is filed under there, in the stack of `mark`.
fn filed_as(app: &str, mark: &str) -> String {
    format!("{app}-{mark}")
}

/// What the key filed there as `name` in the stack of `mark` is for.
pub(crate) fn filed_for<'n>(name: &'n str, mark: &str) -> &'n str {
    name.strip_suffix(mark)
        .and_then(|app| app.strip_suffix('-'))
        .unwrap_or(name)
}

#[cfg(test)]
mod tests;
