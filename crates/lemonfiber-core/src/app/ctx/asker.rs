//! Who asks for what a run does, and what the run has told them once.

use super::Ctx;

/// Who asks for what a run does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// Somebody, now.
    Somebody,
    /// A surface or a job by itself, as a page read again and again does.
    Itself,
}

impl Asker {
    /// Whether nobody asks for it now.
    #[must_use]
    pub const fn is_nobody(self) -> bool {
        matches!(self, Self::Itself)
    }
}

impl Ctx {
    /// The same context, asked by a surface by itself rather than by somebody now.
    #[must_use]
    pub const fn by_itself(mut self) -> Self {
        self.asker = Asker::Itself;
        self
    }

    /// The same context with nobody at a keyboard, as an act that holds the stack asks nothing.
    #[must_use]
    pub(crate) fn asking_nobody(self) -> Self {
        self.with_asking(std::sync::Arc::new(crate::ports::asking::Nobody))
    }

    /// Say `what` through the narrator, where this run has not said it before.
    pub(crate) async fn said_once(&self, what: &str) {
        let is_new = self
            .said
            .lock()
            .is_ok_and(|mut said| said.insert(what.to_owned()));
        if is_new {
            self.narrator.say(what).await;
        }
    }
}
