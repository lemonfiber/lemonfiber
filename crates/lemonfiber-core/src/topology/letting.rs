//! Whether a service behind a fence is let reach the core.

/// Whether the operator lets a service reach the core from behind a fence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Core {
    /// Not, or it is behind none.
    Refused,
    /// It does.
    LetThrough,
}

impl Core {
    /// Whether it is let through.
    #[must_use]
    pub const fn let_through(self) -> bool {
        matches!(self, Self::LetThrough)
    }
}
