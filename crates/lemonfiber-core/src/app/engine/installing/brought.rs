//! What answering the installs a start offers came to, and what it leaves the start to say.

use super::Offline;
use crate::app::project::Loosened;
use crate::model::LifecycleReport;

/// What answering the installs a start offers came to.
#[derive(Debug)]
pub(crate) enum Answered {
    /// Nothing named the offer standing, which is handed back still on offer.
    Unanswered(Offline),
    /// What was installed.
    Installed(Brought),
}

/// What a start installed before it ran.
#[derive(Debug, Default)]
pub(crate) struct Brought {
    /// Each service of every plugin installed, which the start that installed them does not
    /// judge again.
    pub(in crate::app::engine) services: Vec<String>,
    /// Each step after the last of them that did not come through.
    pub(in crate::app::engine) unsettled: Vec<crate::model::Unsettled>,
    /// What the outside watcher lost to them, where it lost anything.
    pub(in crate::app::engine) watched: Option<String>,
    /// Each stopped container said before the yes to be created again.
    pub(in crate::app::engine) created_again: Loosened,
}

impl Brought {
    /// The same, `said` being what was said of the start before the yes to it.
    pub(in crate::app::engine) fn after(mut self, said: &LifecycleReport) -> Self {
        self.created_again = Loosened::from(said);
        self
    }
}

impl From<&LifecycleReport> for Loosened {
    fn from(report: &LifecycleReport) -> Self {
        Self {
            created: report.created_again.clone(),
            unread: report.created_again_unread.clone(),
        }
    }
}

impl LifecycleReport {
    /// Name each stopped container created again before this start: each `said` before the yes
    /// to it, and each it found itself.
    pub(in crate::app::engine) fn creating_again(&mut self, said: Loosened) {
        let every = said.beside(Loosened::from(&*self));
        self.created_again = every.created;
        self.created_again_unread = every.unread;
    }
}
