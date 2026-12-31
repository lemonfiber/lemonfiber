//! What a change to one setting is asked with.
//!
//! Its own value beside the other request shapes, for the reason each of those is: a
//! change carries the setting and three answers about it, and four fields spelled out
//! among one-line rows would make it the longest arm of the dispatcher by some way.
//!
//! The two answers beyond the value are what the operator said about going ahead:
//! reconfiguration weighs a change before it writes and turns away one it cannot show
//! to be safe, and these are how that is answered. Each surface has its own word for the
//! first: a command line carries `--confirm`, and a request body the `offer` its review
//! named itself by. The second is `wait` on both.

use super::Waiting;
use crate::reconfigure::Yes;

/// One setting changed, and what the operator said about going ahead with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The setting to change.
    pub key: String,
    /// What to change it to.
    pub value: String,
    /// How far the operator has said yes to the change.
    ///
    /// Having agreed answers two things, and they are one decision: a change setup
    /// catalogued as consequential is not applied without it, and a change found to be
    /// about to overwrite a hand-edit or interrupt a download is not carried out
    /// without it. It says nothing for a replacement credential: one its service refused,
    /// or that nothing could be reached to prove, is not stored whatever was agreed to.
    pub yes: Yes,
    /// Whether to let anything still coming down finish first.
    ///
    /// The offer a reduction makes rather than a way past it, and the wait is inside
    /// the change for the reason a teardown's is inside the teardown.
    pub waiting: Waiting,
}

impl Setting {
    /// One setting changed with nothing said about it, which is answered with its review.
    #[must_use]
    pub fn to(key: &str, value: &str) -> Self {
        Self {
            key: key.to_owned(),
            value: value.to_owned(),
            yes: Yes::Unsaid,
            waiting: Waiting::Never,
        }
    }

    /// The same, typed as a command.
    #[must_use]
    pub fn typed(mut self) -> Self {
        self.yes = Yes::Typed;
        self
    }

    /// The same, having agreed to what the change costs where `confirmed`.
    #[must_use]
    pub fn agreed(mut self, confirmed: bool) -> Self {
        if confirmed {
            self.yes = Yes::Agreed;
        }
        self
    }

    /// The same, sending back the `offer` its review carried, where there is one.
    #[must_use]
    pub fn offered(mut self, offer: Option<String>) -> Self {
        if let Some(offer) = offer {
            self.yes = Yes::Offer(offer);
        }
        self
    }

    /// The same, having asked for what is still coming down to finish first.
    #[must_use]
    pub const fn waiting(mut self, waiting: Waiting) -> Self {
        self.waiting = waiting;
        self
    }
}
