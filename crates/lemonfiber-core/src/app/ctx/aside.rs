//! Where a command that only answers says what it has to say beside its answer.

use std::borrow::Cow;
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

    /// This context as `command` is carried out in it.
    pub(crate) fn answering(&self, command: &Command) -> Cow<'_, Self> {
        match &self.aside {
            Some(aside) if command.only_answers() => {
                Cow::Owned(self.clone().with_narrator(Arc::clone(aside)))
            }
            _ => Cow::Borrowed(self),
        }
    }
}
