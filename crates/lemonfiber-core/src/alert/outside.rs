//! What is told of an alert beyond this machine.
//!
//! An alert's own sentences may name a title, a member, a device, a path or an address: they
//! quote what a service said. A message to a notifier or a phone takes [`Outside`] and
//! nothing else, and that is made only of words written here or declared with a code, the id
//! of a service the stack runs, and a count. A kind nothing has written words for says that
//! something needs attention, and the console says what.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Alert, Moment};
use crate::app::Ctx;
use crate::queue::Stall;

/// What a kind nobody has written words for says.
const UNWORDED: &str = "Something needs attention. The console says what: lemonfiber ui";

/// What leads the first thing to do.
const TO_DO: &str = "What to do";

/// What leads each thing to do after the first.
const OR: &str = "Or";

/// What leads the words of something that is over.
const OVER: &str = "Over";

/// Words that may leave this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Outside(String);

/// The id of a service, as the stack, an installed plugin or lemonfiber's own record of the
/// keys it handed out holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Named(String);

impl Named {
    /// Every service the stack or an installed plugin declares.
    pub(crate) fn every(ctx: &Ctx) -> BTreeSet<Self> {
        let shipped = ctx.stack.manifest().ok();
        let register = crate::app::plugins::read_or_empty(ctx);
        let brought = register
            .installed()
            .iter()
            .flat_map(|one| &one.services)
            .map(|placed| Self(placed.service.clone()));
        shipped
            .iter()
            .flat_map(|manifest| &manifest.services)
            .map(|service| Self(service.id.clone()))
            .chain(brought)
            .collect()
    }

    /// The service lemonfiber's own record says it handed a key to.
    pub(crate) fn keyed(id: &str) -> Self {
        Self(id.to_owned())
    }

    /// Whether `check` is about this service, which a check names last.
    fn is_checked_by(&self, check: &str) -> bool {
        check
            .strip_suffix(self.0.as_str())
            .is_some_and(|before| before.ends_with('.'))
    }
}

/// What is written about one kind of alert.
struct Words {
    said: &'static str,
    to_do: Vec<&'static str>,
}

impl Words {
    fn new(said: &'static str, to_do: &[&'static str]) -> Self {
        Self {
            said,
            to_do: to_do.to_vec(),
        }
    }

    /// The words written for `kind`, where any are.
    fn of(kind: &str) -> Option<Self> {
        Self::written(kind)
            .or_else(|| Self::stuck(kind))
            .or_else(|| Self::declared(kind))
    }

    /// The words for a kind that is neither a stuck download's nor a code's.
    fn written(kind: &str) -> Option<Self> {
        use crate::health::observed::{CRASH_LOOPING, LEAKING, STOPPED, UNHEALTHY, UNVERIFIED};
        let doctor = "See what is failing (lemonfiber doctor)";
        Some(match kind {
            STOPPED => Self::new(
                "A service has stopped",
                &["Start it again (lemonfiber up)", doctor],
            ),
            CRASH_LOOPING => Self::new("A service keeps restarting and failing", &[doctor]),
            UNHEALTHY => Self::new(
                "A service is running and does not answer as it should",
                &["Give it a moment, then restart it", doctor],
            ),
            LEAKING => Self::new(
                "The download client's traffic is not going through the tunnel",
                &["Stop the download client until the tunnel carries its traffic"],
            ),
            UNVERIFIED => Self::new(
                "Whether the download client is behind the tunnel could not be established",
                &["Check the tunnel is running (lemonfiber doctor)"],
            ),
            crate::app::boot::KIND => Self::new(
                "The stack did not come back after a restart",
                &["Bring it back (lemonfiber up)", doctor],
            ),
            crate::app::member_faults::KIND => {
                Self::new("Something the household uses is not working", &[doctor])
            }
            crate::app::forwarding::NOT_PASSED => Self::new(
                "The forwarded port was not passed to the download client",
                &[doctor],
            ),
            crate::notify::run::CHANNEL_REFUSED => Self::new(
                "Alerts are not reaching everywhere they should",
                &["Check where alerts go (lemonfiber notify list)"],
            ),
            _ => return None,
        })
    }

    /// The words for a download that is stuck.
    fn stuck(kind: &str) -> Option<Self> {
        Stall::ALL
            .into_iter()
            .find(|stall| crate::queue::run::kind_for(*stall) == kind)
            .map(|stall| Self::new(outside(stall), &stall.advice()))
    }

    /// The words a code is declared with, where `kind` is one.
    fn declared(kind: &str) -> Option<Self> {
        crate::error::codes::every_declared()
            .into_iter()
            .find(|declared| declared.code().as_str() == kind)
            .map(|declared| Self::new(declared.meaning(), &[declared.remedy()]))
    }
}

/// What a download stuck as `stall` is told as.
const fn outside(stall: Stall) -> &'static str {
    match stall {
        Stall::RedownloadLoop => "The same download arrives again and again and is never imported",
        Stall::RepeatedImportFailure => "A download cannot be imported",
        Stall::CompletedNotImported => "A download finished and was never imported",
        Stall::Orphaned => "Something was downloaded that no part of the stack asked for",
        Stall::StalledDownload => "A download has stopped moving",
        Stall::WaitingIndefinitely => "Something wanted has not been found",
        Stall::Slow => "A download is moving slowly",
    }
}

impl Outside {
    /// Words written in the source.
    pub(crate) fn written(words: &'static str) -> Self {
        Self(words.to_owned())
    }

    /// `words` about `service`.
    pub(crate) fn about(service: &Named, words: &'static str) -> Self {
        Self(format!("{} {words}", service.0))
    }

    /// What `alert` is told as, naming its service where it is one of `services`.
    pub(crate) fn of(alert: &Alert, services: &BTreeSet<Named>) -> Self {
        let words = Words::of(&alert.kind).unwrap_or_else(|| Words::new(UNWORDED, &[]));
        let about = services
            .iter()
            .filter(|service| service.is_checked_by(&alert.check))
            .max_by_key(|service| service.0.len())
            .map(|service| format!("{}: ", service.0))
            .unwrap_or_default();
        let many = match alert.affected.len() {
            0 | 1 => String::new(),
            count => format!(" ({count} at once)"),
        };
        let over = alert.moment == Moment::Resolved;
        let led = if over {
            format!("{OVER}: ")
        } else {
            String::new()
        };
        let line = format!("{led}{about}{}{many}", words.said);
        if over {
            return Self(line);
        }
        let to_do = words.to_do.iter().enumerate().map(|(at, what)| {
            let first = if at == 0 { TO_DO } else { OR };
            format!("{first}: {what}")
        });
        Self(
            std::iter::once(line)
                .chain(to_do)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// These words and, on a line of its own, that what they tell of happened at `at`, in
    /// seconds since the Unix epoch.
    pub(crate) fn happened(&self, at: u64) -> Self {
        let written = std::time::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(at))
            .and_then(crate::instant::written);
        Self(
            std::iter::once(self.0.clone())
                .chain(written.map(|at| format!("This happened at {at}")))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// The words themselves.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests;
