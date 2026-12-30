//! What the request service held before it started over, kept beside its directory.
//!
//! The directory itself is never moved: a container keeps showing the one it was given. Three
//! names say how far it is. While what it holds is being moved, what is moved and what is not
//! are its two halves; once all of it is, what stands in the directory is new; and once it is
//! put back, what was moved aside is owed nothing.

use std::path::{Path, PathBuf};

use crate::plugin::configuration;
use crate::ports::filesystem::{Confined, Lying, Readable};
use crate::within::{brought_back, cleared, emptied_into, removed, stands};

/// The directory of one service and where what it held is moved to.
pub(super) struct Aside {
    /// The directory the stack stands in.
    stack: PathBuf,
    /// The directory of the service.
    at: PathBuf,
    /// Where part of what it held is.
    part: PathBuf,
    /// Where all of what it held is.
    whole: PathBuf,
    /// What is left of it once it was put back.
    done: PathBuf,
}

impl Aside {
    /// Where what `service` beneath `stack` holds is moved to.
    pub(super) fn of(stack: &Path, service: &str) -> Self {
        let beside = |ending: &str| configuration(stack, &format!("{service}{ending}"));
        Self {
            stack: stack.to_path_buf(),
            at: configuration(stack, service),
            part: beside(".before-starting-over.part"),
            whole: beside(".before-starting-over"),
            done: beside(".before-starting-over.done"),
        }
    }

    /// Whether anything it held is aside.
    pub(super) fn holds(&self) -> bool {
        stands(&self.whole) || stands(&self.part)
    }

    /// Move everything the directory holds aside, or the rest of it, which leaves it empty.
    ///
    /// # Errors
    ///
    /// Why it cannot be, in words.
    pub(super) fn taken(&self, confined: &dyn Confined) -> Result<(), String> {
        if confined.lies(&self.at, &self.stack) == Lying::Escaped {
            return Err(format!("a link stands at {}", self.at.display()));
        }
        if stands(&self.whole) {
            return if stands(&self.at) {
                cleared(&self.at).map_err(|why| said(&why))
            } else {
                Ok(())
            };
        }
        self.swept().map_err(|why| said(&why))?;
        confined
            .made(&self.part, &self.stack, Readable::Private)
            .map_err(|fault| fault.message)?;
        if stands(&self.at) {
            emptied_into(&self.at, &self.part).map_err(|why| said(&why))?;
        }
        std::fs::rename(&self.part, &self.whole).map_err(|why| said(&why))
    }

    /// Put back a copy of everything that is aside, where anything is. What is aside stays
    /// there until it is [`Aside::settled`].
    ///
    /// # Errors
    ///
    /// Why it cannot be, in words that name where it is.
    pub(super) fn put_back(&self) -> Result<(), String> {
        if !self.holds() {
            return Ok(());
        }
        self.returned()
            .map_err(|why| format!("what it held is still at {}: {}", self.kept(), said(&why)))
    }

    /// Take away what is aside once it was put back.
    ///
    /// # Errors
    ///
    /// Why it still counts as aside, in words.
    pub(super) fn settled(&self) -> Result<(), String> {
        if stands(&self.part) {
            std::fs::rename(&self.part, &self.done).map_err(|why| said(&why))?;
        }
        let _ = self.swept();
        Ok(())
    }

    /// Everything that is aside back in the directory, and nothing else there.
    fn returned(&self) -> std::io::Result<()> {
        self.swept()?;
        if stands(&self.whole) {
            if stands(&self.at) {
                cleared(&self.at)?;
            }
            std::fs::rename(&self.whole, &self.part)?;
        }
        std::fs::create_dir_all(&self.at)?;
        brought_back(&self.part, &self.at)
    }

    /// Where what it held is, for somebody to read.
    fn kept(&self) -> String {
        let held = [&self.whole, &self.part].into_iter().find(|at| stands(at));
        held.unwrap_or(&self.done).display().to_string()
    }

    /// Take away what was moved aside, and whether nothing of it is left.
    pub(super) fn forgotten(&self) -> bool {
        [&self.whole, &self.part, &self.done]
            .into_iter()
            .all(|at| !stands(at) || removed(at).is_ok())
    }

    /// Take away what is left of one that was put back.
    fn swept(&self) -> std::io::Result<()> {
        if stands(&self.done) {
            removed(&self.done)?;
        }
        Ok(())
    }
}

/// `why` in the platform's words.
fn said(why: &std::io::Error) -> String {
    why.to_string()
}

#[cfg(test)]
mod tests;
