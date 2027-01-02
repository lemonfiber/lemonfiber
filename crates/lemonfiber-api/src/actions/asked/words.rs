//! The bare words a request carries, each read into what it means once.

use serde::Deserialize;

/// Whether an action is carried out, or rehearsed.
///
/// A reading of the bare word a request carries, for the reason [`Disturbing`] is
/// one: `--dry-run` on a command line and `dry_run` in a request body are one word
/// that is there or is not, and which way round it reads is decided here, once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "bool")]
pub enum Running {
    /// Carried out, which is what an action does unless asked otherwise.
    #[default]
    ForReal,
    /// Rehearsed: what it would do is said, and none of it is done.
    AsARehearsal,
}

impl From<bool> for Running {
    fn from(asked: bool) -> Self {
        if asked {
            Self::AsARehearsal
        } else {
            Self::ForReal
        }
    }
}

impl Running {
    /// Whether the run this reaches is a rehearsal.
    #[must_use]
    pub const fn rehearses(self) -> bool {
        matches!(self, Self::AsARehearsal)
    }
}

/// Whether a one-time code is given beside a personal link.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "bool")]
pub enum Coded {
    /// The link alone.
    #[default]
    LinkAlone,
    /// A code too.
    Too,
}

impl From<bool> for Coded {
    fn from(asked: bool) -> Self {
        if asked { Self::Too } else { Self::LinkAlone }
    }
}

impl Coded {
    /// Whether a code is given too.
    #[must_use]
    pub const fn too(self) -> bool {
        matches!(self, Self::Too)
    }
}

/// What a removal does with what a service keeps in Docker volumes without a name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "bool")]
pub enum Volumes {
    /// Copied to a directory of the service's own first.
    #[default]
    CopiedOut,
    /// Left there, where only Docker lists them.
    Left,
}

impl From<bool> for Volumes {
    fn from(asked: bool) -> Self {
        if asked { Self::Left } else { Self::CopiedOut }
    }
}

impl Volumes {
    /// Whether it is left in them.
    #[must_use]
    pub const fn is_left(self) -> bool {
        matches!(self, Self::Left)
    }
}

/// Whether a device of whoever is given a new way in is lost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "bool")]
pub enum Device {
    /// None was said to be.
    #[default]
    Kept,
    /// One is.
    Lost,
}

impl From<bool> for Device {
    fn from(asked: bool) -> Self {
        if asked { Self::Lost } else { Self::Kept }
    }
}

impl Device {
    /// Whether one is lost.
    #[must_use]
    pub const fn is_lost(self) -> bool {
        matches!(self, Self::Lost)
    }
}

/// Whether a run-and-exit service runs when one of its times falls due, or at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "bool")]
pub enum Timing {
    /// When one of its times falls due or a run is owed.
    #[default]
    WhenDue,
    /// At once, whether or not one of its times fell due.
    AtOnce,
}

impl From<bool> for Timing {
    fn from(asked: bool) -> Self {
        if asked { Self::AtOnce } else { Self::WhenDue }
    }
}

impl Timing {
    /// Whether the run this reaches is asked for at once.
    #[must_use]
    pub const fn at_once(self) -> bool {
        matches!(self, Self::AtOnce)
    }
}

/// Whether a run includes the checks that disturb a running system.
///
/// A reading of the bare word a surface carries rather than a fourth flag among three:
/// `--fix-disruptive` on a command line and a `disruptive` in a request body are one
/// word, and which way round it reads is decided here, once. A surface that read it the
/// other way round would drop the default route out from under a stack nobody asked it
/// to disturb.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "bool")]
pub enum Disturbing {
    /// Not said at all, which every action but one that only disturbs reads as left out.
    #[default]
    Unsaid,
    /// Left out, because the request said so.
    Left,
    /// Included, because the operator asked for them.
    Included,
}

impl From<bool> for Disturbing {
    fn from(asked: bool) -> Self {
        if asked { Self::Included } else { Self::Left }
    }
}

impl Disturbing {
    /// Whether the command this reaches is told to include them.
    #[must_use]
    pub const fn included(self) -> bool {
        matches!(self, Self::Included)
    }

    /// Whether an action that does nothing but disturb may run: asked for, or not said.
    #[must_use]
    pub const fn allowed(self) -> bool {
        matches!(self, Self::Included | Self::Unsaid)
    }
}
