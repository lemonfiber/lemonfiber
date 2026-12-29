//! Whether a household member can play anything in a browser: a warning where somebody is
//! in the household and nothing plays, which can be set aside, and information otherwise.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::{Problem, Remedy};
use crate::ports::service::Member;
use crate::screening::Lacking;

/// The name this check and anything answering it share.
pub(crate) const CHECK: &str = "services.browser-playing";

/// The heading an operator reads this under.
const TITLE: &str = "Members can play in a browser";

/// Whether anybody is in the household, an open invitation included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Household {
    /// Somebody is.
    Somebody,
    /// Nobody is.
    Nobody,
    /// The media server would not say.
    Unread,
}

impl Household {
    /// Whether anybody but whoever runs the media server is among the `accounts` it holds,
    /// where it said which.
    #[must_use]
    pub(crate) fn of(accounts: Option<&[Member]>) -> Self {
        match accounts {
            None => Self::Unread,
            Some(accounts) if accounts.iter().any(|one| !one.access.administrator) => {
                Self::Somebody
            }
            Some(_) => Self::Nobody,
        }
    }
}

/// What a browser lacks to play anything, and who is there to miss it.
pub(crate) struct PlayingCheck {
    /// What it lacks, where it lacks anything.
    lacking: Option<Lacking>,
    /// Who is there.
    household: Household,
}

impl PlayingCheck {
    /// A check over what is `lacking`, for a `household`.
    #[must_use]
    pub(crate) const fn new(lacking: Option<Lacking>, household: Household) -> Self {
        Self { lacking, household }
    }

    /// What it comes to.
    fn verdict(&self) -> Verdict {
        let Some(lacking) = &self.lacking else {
            return Verdict::Pass { note: None };
        };
        match self.household {
            Household::Somebody => Verdict::Warn(unplayable(lacking)),
            Household::Nobody => Verdict::Pass {
                note: Some(format!(
                    "nobody is in the household yet, and nothing would play in a browser: {}",
                    lacking.said()
                )),
            },
            Household::Unread => Verdict::Skipped {
                reason: format!(
                    "the media server would not say who is in the household. Nothing plays in \
                     a browser: {}",
                    lacking.said()
                ),
            },
        }
    }
}

/// The warning, naming the way out and how it is set aside.
fn unplayable(lacking: &Lacking) -> Problem {
    Problem::new(
        lacking.code(),
        "Members of your household cannot play anything in a browser",
        "Their page offers no playing and says where the household watches instead. The app \
         and the media server's own apps play as they did.",
        lacking.remedy(),
    )
    .or_try(
        Remedy::new("Set this aside where nobody needs to watch in a browser")
            .with_detail(format!("lemonfiber doctor --accept {CHECK}")),
    )
    .with_detail(lacking.said())
}

#[async_trait]
impl Check for PlayingCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            self.verdict(),
        )]
    }
}

#[cfg(test)]
mod tests;
