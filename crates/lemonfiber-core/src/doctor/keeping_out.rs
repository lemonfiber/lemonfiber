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
use crate::error::codes::guard::{BESIDE, OWED, SHUT, TRIED, UNREFUSED};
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

/// A key lemonfiber made at a media server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// Whom it was made for.
    pub holder: Holder,
    /// Its SHA-256.
    pub hash: String,
    /// The media server it is at, where its service uses another one now.
    pub former: Option<String>,
}

/// Several services that could each be the stream guard, none of them chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contested {
    /// Which they are.
    pub said: String,
    /// The command that chooses one.
    pub choosing: String,
}

/// The stream guard, and the keys it is to refuse.
pub struct Guard {
    /// The plugin that brought it.
    pub plugin: Option<String>,
    /// Whether it speaks the minor a guard refuses them from.
    pub keeps: bool,
    /// The guard as the core asks it, absent where it cannot be asked.
    pub service: Option<Arc<dyn Guarding>>,
    /// Each key a media server here lists, or listed when it was last read where it does not
    /// answer now.
    pub keys: Vec<Key>,
    /// Whether every media server a key can be at listed what it holds.
    pub whole: bool,
    /// Whether it is owed what it enforces since a restore.
    pub owed: bool,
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
    /// The command that chooses it.
    pub choosing: String,
}

/// Reports a key the stream guard does not refuse, and each try to use one through it.
pub struct GuardedKeysCheck {
    /// The guard, absent where the stack runs none, or why none of several is asked.
    guard: Result<Option<Guard>, Contested>,
    /// What is said of each guard the operator declared unmanaged, which is told of no key.
    theirs: Vec<String>,
}

impl GuardedKeysCheck {
    /// A check over the guard given, or over why none of several is asked.
    #[must_use]
    pub const fn new(guard: Result<Option<Guard>, Contested>, theirs: Vec<String>) -> Self {
        Self { guard, theirs }
    }
}

#[async_trait]
impl Check for GuardedKeysCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        ran(&self.guard, &self.theirs)
            .await
            .into_iter()
            .map(|verdict| Finding::in_category(Category::Services, CHECK, TITLE, verdict))
            .collect()
    }
}

/// What the guard refuses, and who tried it.
async fn ran(guard: &Result<Option<Guard>, Contested>, theirs: &[String]) -> Vec<Verdict> {
    let mut said = match guard {
        Ok(Some(guard)) => {
            let mut said = asked(guard).await;
            let shut = said
                .iter()
                .any(|one| matches!(one, Verdict::Warn(problem) if problem.code == SHUT));
            if guard.owed && !shut {
                said.push(Verdict::Warn(owed()));
            }
            said.extend(guard.beside.iter().map(|one| Verdict::Warn(beside(one))));
            said
        }
        Ok(None) if theirs.is_empty() => vec![Verdict::Skipped {
            reason: "this stack has no stream guard that lemonfiber manages, so it has none to \
                     tell of a key"
                .to_owned(),
        }],
        Ok(None) => Vec::new(),
        Err(contested) => vec![Verdict::Unverified {
            reason: contested.said.clone(),
            remedy: Remedy::new("Choose which one guards the media server's streams")
                .with_detail(contested.choosing.clone()),
        }],
    };
    said.extend(theirs.iter().map(|one| Verdict::Unverified {
        reason: one.clone(),
        remedy: Remedy::new(
            "Have that guard refuse each request that carries a key with one of these SHA-256, or \
             take it out of what you declared unmanaged",
        ),
    }));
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
        .map(|one| Verdict::Warn(attempted(one, keys, guard.whole)))
        .collect();
    if let Some(held) = held {
        said.extend(
            keys.iter()
                .filter(|key| !held.kept_out.contains(&key.hash))
                .map(|key| Verdict::Warn(unrefused(&key.holder))),
        );
    } else {
        said.push(Verdict::Warn(shut()));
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

/// A guard that was handed nothing to enforce.
fn shut() -> Problem {
    Problem::new(
        SHUT,
        "the stream guard holds nothing to enforce yet, so it lets nobody in",
        "The household cannot reach the media server through it, and no key works there either",
        Remedy::new("Hand it what it enforces").with_detail("lemonfiber seed"),
    )
}

/// A guard that was not handed what it enforces since a restore.
fn owed() -> Problem {
    Problem::new(
        OWED,
        "the stream guard was not handed what it enforces since a restore",
        "Until it is, it may let nobody in, or go by an older list that does not refuse each of \
         lemonfiber's own keys",
        Remedy::new("Hand it what it enforces").with_detail("lemonfiber seed"),
    )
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
    let action = format!("Remove it, or choose it with {}", one.choosing);
    let remedy = Remedy::new(action);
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

/// The tries `tried` tells of, naming whose key it is among `keys`, which are `whole` where
/// every media server in use listed what it holds.
fn attempted(tried: &Tried, keys: &[Key], whole: bool) -> Problem {
    let key = keys.iter().find(|key| key.hash == tried.key);
    let holding = match key {
        Some(key) => match &key.former {
            Some(server) => format!("{}'s former key at {server}", key.holder.name),
            None => format!("{}'s media server key", key.holder.name),
        },
        None if whole => "a media server key lemonfiber no longer finds there".to_owned(),
        None => "one of lemonfiber's own media server keys, whose could not be read,".to_owned(),
    };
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
    Problem::new(
        TRIED,
        format!("{holding} was tried from {} {often}", tried.from),
        detail,
        replacing(key, whole),
    )
}

/// What to do about a try with `key`, or with one that is not known.
fn replacing(key: Option<&Key>, whole: bool) -> Remedy {
    let rotate = crate::plugin::rotate_command;
    match key {
        Some(Key {
            former: Some(server),
            ..
        }) => Remedy::new(format!(
            "Have it revoked at {server}, which has to answer for that, and find out what runs at \
             that address"
        ))
        .with_detail("lemonfiber seed"),
        Some(key) => Remedy::new("Replace the key, and find out what runs at that address")
            .with_detail(rotate(key.holder.credential)),
        None if whole => Remedy::new(
            "That key opens nothing here once the media server no longer lists it; find out \
             what runs at that address",
        ),
        None => Remedy::new(
            "A media server did not list its keys, so replace both once it answers, and find out \
             what runs at that address",
        )
        .with_detail(
            crate::app_keys::MINTED_FOR
                .iter()
                .map(|app| rotate(holder(app).credential))
                .collect::<Vec<_>>()
                .join("; "),
        ),
    }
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
