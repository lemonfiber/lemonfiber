//! The keys lemonfiber makes on a media server it does not run.
//!
//! A key administers the whole server, and somebody else's may be filed under any name, a
//! name lemonfiber files its own under among them. So a key is lemonfiber's by its SHA-256
//! alone, written down as the server answers it: one that is not written down is not read
//! as lemonfiber's, and never revoked. Each is filed under a name ending in this stack's
//! mark. Nothing here keeps a key itself.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::client::Call;
use serde::{Deserialize, Serialize};

use super::{recorded, Connected, UNREAD};
use crate::app::{record, Ctx};
use crate::config::paths;
use crate::ports::digest::sha256;
use crate::ports::service::Dated;

/// Said of a key lemonfiber did not write down as one it made.
const NOT_OURS: &str = "lemonfiber did not make this key, so it is left as it is";

/// Said where keys are filed under a name of lemonfiber's that it did not all make.
const NOT_ALL_OURS: &str = "keys lemonfiber did not make are filed under a name of its own there, \
                            so it cannot say when its own were used";

/// Said where the connection ended while a key was being asked about.
const ENDED: &str = "lemonfiber is no longer connected to this media server";

/// Said where what crossed is not what the act posts or answers.
const MISREAD: &str = "what was asked about a key could not be read, so nothing was done with it";

/// One key lemonfiber made there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Made {
    /// The name it is filed under there.
    pub(crate) app: String,
    /// Its SHA-256.
    pub(crate) sha256: String,
}

/// The keys lemonfiber made on the server it is connected to.
pub(super) struct Keys {
    ctx: Ctx,
    mark: String,
}

impl Keys {
    /// The keys whose names end in `mark`, as the record beside `ctx` holds them.
    pub(super) fn of(ctx: &Ctx, mark: String) -> Self {
        Self {
            ctx: ctx.clone(),
            mark,
        }
    }

    /// What an act on a key posts, asked by the name lemonfiber files it under.
    pub(super) fn asking(&self, call: Call<'_>) -> Result<Option<String>, String> {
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
            self.change(&|connected| {
                if !connected.minting.contains(&app) {
                    connected.minting.push(app.clone());
                }
            })?;
        }
        serde_json::to_string(&serve::mint::Asked { app })
            .map(Some)
            .map_err(|_| MISREAD.to_owned())
    }

    /// What the answer of an act on a key says, of the keys lemonfiber made alone.
    pub(super) fn answering(&self, call: Call<'_>, answer: &str) -> Result<Option<String>, String> {
        match call.operation {
            "mint" => {
                let app = self.marked(call.asked)?;
                let key: String = posted(answer)?;
                self.change(&|connected| {
                    connected.minting.retain(|one| *one != app);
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

    /// The name lemonfiber files the key `asked` names under there.
    fn marked(&self, asked: &str) -> Result<String, String> {
        let asked: serve::mint::Asked = posted(asked)?;
        Ok(format!("{}-{}", asked.app, self.mark))
    }

    /// The record as it stands.
    fn made(&self) -> Result<Connected, String> {
        recorded(&self.ctx)
            .map_err(|_| UNREAD.to_owned())?
            .ok_or_else(|| ENDED.to_owned())
    }

    /// Change the record as `change` does.
    fn change(&self, change: &dyn Fn(&mut Connected)) -> Result<(), String> {
        self.made()?;
        record::changed::<Option<Connected>>(&self.ctx, paths::CONNECTED, &mut |kept| {
            if let Some(connected) = kept {
                change(connected);
            }
        })
        .map_err(|problem| problem.summary)
    }
}

/// `text` read as what an act posts or answers.
fn posted<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|_| MISREAD.to_owned())
}

#[cfg(test)]
mod tests;
