//! Who asks for what a run does.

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

/// Where a run stands while a service is held back until somebody is kept out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keeping {
    /// It is held back from this run as from everything else.
    Outside,
    /// This run keeps them out, so it reaches that service.
    Inside,
}
