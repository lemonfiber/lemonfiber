//! Where a command that only answers says what it has to say beside its answer.

use std::sync::Arc;

use super::Ctx;
use crate::app::Command;
use crate::ports::Narrator;

impl Ctx {
    /// The same context, a command that only answers saying whatever it has to say beside that
    /// answer to `aside`, for a surface whose answer has to be one document.
    #[must_use]
    pub fn with_aside(mut self, aside: Arc<dyn Narrator>) -> Self {
        self.aside = Some(aside);
        self
    }

    /// The context `command` is carried out in where that is another than this one: a command
    /// that only answers, beside whose answer something may be said.
    pub(crate) fn answering(&self, command: &Command) -> Option<Box<Self>> {
        self.aside
            .as_ref()
            .filter(|_| command.only_answers())
            .map(|aside| Box::new(self.clone().with_narrator(Arc::clone(aside))))
    }
}
