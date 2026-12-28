//! One thing worth telling the operator, and which way it went.

use serde::{Deserialize, Serialize};

use super::notification::Notification;
use crate::condition::Condition;
use crate::error::{Remedy, Severity};

/// Which way a condition went.
///
/// Both directions are worth saying and neither is worth saying twice. An operator
/// told a disk filled up and never told it was resolved goes on believing it — so
/// resolution is an alert in its own right rather than the absence of one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Moment {
    /// It started.
    Onset,
    /// It stopped, having previously started.
    Resolved,
}

impl Moment {
    /// How this reads in front of what happened.
    #[must_use]
    pub const fn said(self) -> &'static str {
        match self {
            Self::Onset => "started",
            Self::Resolved => "resolved",
        }
    }
}

/// One interruption: what happened, which way, and how much it matters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Alert {
    /// What names this alert rather than this event: the same on an onset and on the
    /// resolution that ends it, and different the next time the same thing goes wrong —
    /// the check and which recurrence of it this is.
    ///
    /// So a client can close what it opened without comparing sentences. Absent on an
    /// alert recorded before alerts carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The check this came from, so an alert and its condition cannot drift apart.
    /// Where several were grouped, the first of them.
    pub check: String,
    /// What kind of event it is, shared by every instance of it.
    pub kind: String,
    /// Which of the closed list of notification kinds this alert is, so a client can
    /// offer a switch for it. A problem on an alert recorded before alerts carried one.
    #[serde(default)]
    #[schemars(required)]
    pub notification: Notification,
    /// Which way it went.
    pub moment: Moment,
    /// How much it matters. A resolution takes the severity of what resolved,
    /// because "the critical thing is over" is itself worth the attention the
    /// critical thing had.
    pub severity: Severity,
    /// What happened, in the words the condition was raised with.
    pub summary: String,
    /// What it costs the operator, which is the half between the event and the
    /// fix. "The tunnel dropped" and "restart the gateway" leave whoever reads
    /// them to work out for themselves whether anything leaked.
    pub meaning: String,
    /// What to do about it, most likely first. An alert that says what happened
    /// and not what to do is a notification, which is a different and worse thing.
    #[serde(deserialize_with = "crate::condition::fault::kept")]
    pub remedies: Vec<Remedy>,
    /// Every check this alert speaks for, the first being [`Self::check`]. More
    /// than one where the same event was grouped across several services.
    pub affected: Vec<String>,
    /// How the service it is about exited, where it has and the engine said;
    /// where several were grouped, how the first of them did.
    ///
    /// The technical half of what happened, kept out of the summary so the plain
    /// words lead, and here for whoever wants the code.
    pub exit: Option<i32>,
}

impl Alert {
    /// The alert a condition earns right now, or nothing where it earns none.
    ///
    /// `told` is the recurrence an operator was last notified about, so a fault that
    /// is still the same fault says nothing. A condition that has cleared since they
    /// were told is a resolution, which is news.
    #[must_use]
    pub fn of(condition: &Condition, told: Option<u32>) -> Option<Self> {
        let moment = if condition.is_raised() {
            (told != Some(condition.recurrences)).then_some(Moment::Onset)
        } else {
            // Resolution is only news to somebody who heard about the onset.
            (told == Some(condition.recurrences)).then_some(Moment::Resolved)
        }?;
        Some(Self {
            id: Some(Self::named(&condition.check, condition.recurrences)),
            check: condition.check.clone(),
            kind: condition.kind.clone(),
            notification: Notification::of(&condition.kind, condition.severity),
            moment,
            severity: condition.severity,
            summary: condition.summary.clone(),
            meaning: condition.meaning.clone(),
            remedies: condition.remedies.clone(),
            affected: vec![condition.check.clone()],
            exit: condition.exit,
        })
    }

    /// What a household member is told on their own stream when something they asked
    /// for arrives: the household's words, naming the title, and nothing of the stack.
    #[must_use]
    pub fn ready(ask: &str, title: &str) -> Self {
        let check = Notification::Ready.word();
        Self {
            id: Some(Self::named(check, ask)),
            check: check.to_owned(),
            kind: check.to_owned(),
            notification: Notification::Ready,
            moment: Moment::Onset,
            severity: Severity::Advisory,
            summary: format!("{}: {title}", crate::notify::fanning::READY),
            meaning: "It is in the library now.".to_owned(),
            remedies: vec![Remedy::new("Open it from the library.")],
            affected: Vec::new(),
            exit: None,
        }
    }

    /// What names the alert a check raises at one recurrence of it.
    #[must_use]
    pub fn named(check: &str, recurrence: impl std::fmt::Display) -> String {
        format!("{check}#{recurrence}")
    }

    /// Whether this is loud enough to interrupt someone who asked for quiet.
    ///
    /// Only the critical, and only on the way in. A resolution is good news and can
    /// wait for morning; a leak cannot.
    #[must_use]
    pub(crate) const fn overrides_quiet(&self) -> bool {
        matches!(self.severity, Severity::Critical) && matches!(self.moment, Moment::Onset)
    }

    /// The line an operator reads.
    ///
    /// Where the alert speaks for several services, it says so rather than naming
    /// one and leaving the rest to be discovered separately.
    #[must_use]
    pub fn said(&self) -> String {
        let others = self.affected.len().saturating_sub(1);
        if others == 0 {
            return format!("{} — {}", self.summary, self.moment.said());
        }
        format!(
            "{} — {}, and {others} other service{}",
            self.summary,
            self.moment.said(),
            crate::plural::s(others)
        )
    }

    /// The line an operator reads, and what to do about it, for a message that is all of
    /// lemonfiber they have in hand: every remedy with its command where that fits in
    /// [`MOST_TOLD`], and otherwise the first and where the rest is.
    #[must_use]
    pub(crate) fn told(&self) -> String {
        let said = self.said();
        let (Moment::Onset, Some((first, rest))) = (self.moment, self.remedies.split_first())
        else {
            return said;
        };
        let first = format!("{TO_DO}: {}", worded(first));
        let every: Vec<String> = [said.clone(), first.clone()]
            .into_iter()
            .chain(
                rest.iter()
                    .map(|remedy| format!("{OR}: {}", worded(remedy))),
            )
            .collect();
        let every = every.join("\n");
        if rest.is_empty() || every.len() <= MOST_TOLD {
            every
        } else {
            [said.as_str(), &first, ELSEWHERE].join("\n")
        }
    }
}

/// The most bytes a message holds before only its first remedy is told: what ntfy takes as
/// a message rather than as a file beside one.
const MOST_TOLD: usize = 4096;

/// What leads the first remedy.
const TO_DO: &str = "What to do";

/// What leads each remedy after the first.
const OR: &str = "Or";

/// Where the remedies a message has no room for are.
const ELSEWHERE: &str = "The console holds what else to try: lemonfiber ui";

/// `remedy` as one line of text, with what it names after it.
fn worded(remedy: &Remedy) -> String {
    match &remedy.detail {
        Some(detail) => format!("{} ({detail})", remedy.action),
        None => remedy.action.clone(),
    }
}

#[cfg(test)]
mod tests;
