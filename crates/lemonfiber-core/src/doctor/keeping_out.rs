//! Whether the stream guard refuses the keys lemonfiber made at the media server for
//! services of its own, and who tried to use one through it.
//!
//! Each of those keys administers the whole media server. Nothing in the house uses one
//! through the guard, so a request there that carries one is somebody holding a copy.
//! What the guard cannot see is said with every answer: a use from inside the stack's
//! networks or on this machine goes past it.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::guard::{BESIDE, TRIED, UNREFUSED};
use crate::error::{Diagnose as _, Problem, Remedy};
use crate::ports::service::{Guarding, Tried};

/// The name this check and anything answering it share.
const CHECK: &str = "services.guarded-keys";

/// The heading an operator reads this under.
const TITLE: &str = "lemonfiber's own media server keys at the stream guard";

/// What the guard never sees.
const UNSEEN: &str = "a use of one inside the stack's networks or on this machine is not seen \
                      there";

/// A service one of the keys was made for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// What the service is called in front of an operator.
    pub name: &'static str,
    /// The credential its key is held as.
    pub credential: &'static str,
}

/// The stream guard, and the keys it is to refuse.
pub struct Guard {
    /// The plugin that brought it.
    pub plugin: Option<String>,
    /// Whether it speaks the minor a guard refuses them from.
    pub keeps: bool,
    /// The guard as the core asks it, absent where it cannot be asked.
    pub service: Option<Arc<dyn Guarding>>,
    /// Each key a media server here lists, by its SHA-256 and whom it was made for.
    pub keys: Vec<(Holder, String)>,
    /// Whether every media server a key can be at listed what it holds.
    pub whole: bool,
    /// Each other guard here that still enforces what it was once handed.
    pub beside: Vec<Beside>,
}

/// A guard beside the one in force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beside {
    /// What is said of it.
    pub said: String,
    /// The plugin that brought it.
    pub plugin: Option<String>,
}

/// Reports a key the stream guard does not refuse, and each try to use one through it.
pub struct GuardedKeysCheck {
    /// The guard, absent where the stack runs none, or why none of several is asked.
    guard: Result<Option<Guard>, String>,
}

impl GuardedKeysCheck {
    /// A check over the guard given, or over why none of several is asked.
    #[must_use]
    pub const fn new(guard: Result<Option<Guard>, String>) -> Self {
        Self { guard }
    }
}

#[async_trait]
impl Check for GuardedKeysCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        ran(&self.guard)
            .await
            .into_iter()
            .map(|verdict| Finding::in_category(Category::Services, CHECK, TITLE, verdict))
            .collect()
    }
}

/// What the guard refuses, and who tried it.
async fn ran(guard: &Result<Option<Guard>, String>) -> Vec<Verdict> {
    let guard = match guard {
        Ok(guard) => guard,
        Err(why) => {
            return vec![Verdict::Unverified {
                reason: why.clone(),
                remedy: Remedy::new("Choose which one guards the media server's streams")
                    .with_detail("lemonfiber wiring fill"),
            }]
        }
    };
    let Some(guard) = guard else {
        return vec![Verdict::Skipped {
            reason: "this stack has no stream guard, so nothing stands in front of its media \
                     server to refuse a key"
                .to_owned(),
        }];
    };
    let mut said = asked(guard).await;
    said.extend(guard.beside.iter().map(|one| Verdict::Warn(beside(one))));
    said
}

/// What `guard`, the one in force, refuses, and who tried it.
async fn asked(guard: &Guard) -> Vec<Verdict> {
    if !guard.keeps {
        return vec![Verdict::Warn(unkeeping(guard.plugin.as_deref()))];
    }
    let Some(service) = &guard.service else {
        return vec![unread("it does not answer over its contract")];
    };
    let (held, tried) = match (service.guarding().await, service.tried().await) {
        (Ok(held), Ok(tried)) => (held, tried),
        (Err(failure), _) | (_, Err(failure)) => {
            return vec![unread(&failure.problem().summary)];
        }
    };
    let keys = guard.keys.as_slice();
    let mut said: Vec<Verdict> = tried
        .iter()
        .map(|one| Verdict::Warn(attempted(one, keys)))
        .collect();
    if let Some(held) = held {
        said.extend(
            keys.iter()
                .filter(|(_, key)| !held.kept_out.contains(key))
                .map(|(holder, _)| Verdict::Warn(unrefused(holder))),
        );
    }
    if !guard.whole {
        said.push(Verdict::Unverified {
            reason:
                "the key list of a media server could not be read, so whether the stream guard \
                     refuses each of lemonfiber's own keys is not known"
                    .to_owned(),
            remedy: Remedy::new("Check the media server is running")
                .with_detail("lemonfiber status"),
        });
    }
    if said.is_empty() {
        said.push(Verdict::Pass {
            note: Some(format!(
                "the stream guard refuses each, and nobody tried one there; {UNSEEN}"
            )),
        });
    }
    said
}

/// The guard cannot be asked, for `why`.
fn unread(why: &str) -> Verdict {
    Verdict::Unverified {
        reason: format!(
            "the stream guard could not be asked who tried one of lemonfiber's own keys: {why}"
        ),
        remedy: Remedy::new("Check the stream guard is running").with_detail("lemonfiber status"),
    }
}

/// A guard, brought by `plugin`, that refuses none of the keys.
fn unkeeping(plugin: Option<&str>) -> Problem {
    let remedy = Remedy::new("Update the stream guard's plugin to one that refuses them");
    Problem::new(
        UNREFUSED,
        "the stream guard does not refuse lemonfiber's own media server keys",
        "Somebody holding a copy of one could use it through the guard, and nothing would say \
         so. Each administers the whole media server",
        match plugin {
            Some(plugin) => remedy.with_detail(format!("lemonfiber plugin update {plugin}")),
            None => remedy,
        },
    )
}

/// Another guard that nothing is told of any more.
fn beside(one: &Beside) -> Problem {
    let remedy = Remedy::new("Remove it, or choose it with lemonfiber wiring fill");
    Problem::new(
        BESIDE,
        one.said.clone(),
        "Somebody holding a copy of such a key could use it through that guard where it reaches \
         the media server, and nothing would say so",
        match &one.plugin {
            Some(plugin) => remedy.with_detail(format!("lemonfiber plugin remove {plugin}")),
            None => remedy,
        },
    )
}

/// A key of `holder`'s the guard answers it does not refuse.
fn unrefused(holder: &Holder) -> Problem {
    Problem::new(
        UNREFUSED,
        format!(
            "the stream guard does not refuse {}'s media server key",
            holder.name
        ),
        "Somebody holding a copy of it could use it through the guard, and nothing would say \
         so. It administers the whole media server",
        Remedy::new("Seed again so the stream guard is told of it").with_detail("lemonfiber seed"),
    )
}

/// The tries `tried` tells of, naming whose key it is among `keys`.
fn attempted(tried: &Tried, keys: &[(Holder, String)]) -> Problem {
    let holder = keys
        .iter()
        .find(|(_, key)| *key == tried.key)
        .map(|(holder, _)| holder);
    let whose = holder.map_or_else(
        || "a media server key lemonfiber no longer finds there".to_owned(),
        |holder| format!("{}'s media server key", holder.name),
    );
    let often = match tried.times {
        1 => format!("once, at {}", instant(tried.last)),
        times => format!(
            "{times} times, first at {} and last at {}",
            instant(tried.first),
            instant(tried.last)
        ),
    };
    let detail = format!(
        "The stream guard refused each. Nothing in the house uses that key there, so somebody \
         holds a copy of it; {UNSEEN}"
    );
    let remedy = holder.map_or_else(
        || {
            Remedy::new(
                "That key opens nothing here once the media server no longer lists it; find out \
                 what runs at that address",
            )
        },
        |holder| {
            Remedy::new("Replace the key, and find out what runs at that address")
                .with_detail(crate::plugin::rotate_command(holder.credential))
        },
    );
    Problem::new(
        TRIED,
        format!("{whose} was tried from {} {often}", tried.from),
        detail,
        remedy,
    )
}

/// `at`, in seconds since the Unix epoch, as a report writes a moment.
fn instant(at: u64) -> String {
    crate::app::ctx::instant(i64::try_from(at).unwrap_or(i64::MAX))
}

/// The service the key filed under `app` was made for.
pub(crate) fn holder(app: &str) -> Holder {
    if app == crate::app_keys::DECLINE_APP {
        Holder {
            name: "the decline service",
            credential: crate::app::credentials::DECLINE_KEY,
        }
    } else {
        Holder {
            name: "the request gate",
            credential: crate::app::credentials::GATE_KEY,
        }
    }
}

#[cfg(test)]
mod tests;
