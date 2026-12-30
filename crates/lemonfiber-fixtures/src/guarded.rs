//! A guard that keeps every envelope it is handed, and answers as it is set.

use std::sync::Mutex;

use async_trait::async_trait;
use lemonfiber_ports::service::{Failure, Guarded, Guarding, Presented, Tried};

/// What a guard does with an envelope it is handed.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Taking {
    /// It takes it.
    #[default]
    Whole,
    /// It takes it and leaves the keys it names out of what it enforces.
    Keyless,
    /// It refuses it.
    Refusing,
}

/// A guard keeping every envelope it is handed, enforcing nothing it is asked about unless
/// set to, and refusing each envelope where built refusing.
#[derive(Default)]
pub struct Kept {
    handed: Mutex<Vec<Guarded>>,
    taking: Taking,
    enforced: Option<Guarded>,
    tries: Vec<Tried>,
    untold: bool,
    unlisted: bool,
}

impl Kept {
    /// A guard that keeps each envelope and refuses it.
    #[must_use]
    pub fn refusing() -> Self {
        Self {
            taking: Taking::Refusing,
            ..Self::default()
        }
    }

    /// The same, enforcing `held` until it takes another envelope.
    #[must_use]
    pub fn enforcing(self, held: Guarded) -> Self {
        Self {
            enforced: Some(held),
            ..self
        }
    }

    /// The same, answering `tries` for who tried a key it keeps out.
    #[must_use]
    pub fn tried(self, tries: Vec<Tried>) -> Self {
        Self { tries, ..self }
    }

    /// The same, not answering what it enforces.
    #[must_use]
    pub fn untold(self) -> Self {
        Self {
            untold: true,
            ..self
        }
    }

    /// The same, not answering who tried a key it keeps out.
    #[must_use]
    pub fn unlisted(self) -> Self {
        Self {
            unlisted: true,
            ..self
        }
    }

    /// The same, taking each envelope and leaving the keys it names out of what it enforces.
    #[must_use]
    pub fn keyless(self) -> Self {
        Self {
            taking: Taking::Keyless,
            ..self
        }
    }

    /// What it enforces: the last envelope it took, or the one it was set to.
    #[must_use]
    pub fn enforced(&self) -> Option<Guarded> {
        let mut taken = (self.taking != Taking::Refusing)
            .then(|| self.handed().pop())
            .flatten();
        if let Some(taken) = taken.as_mut().filter(|_| self.taking == Taking::Keyless) {
            taken.kept_out.clear();
        }
        self.enforced.as_ref()?;
        taken.or_else(|| self.enforced.clone())
    }

    /// Every envelope handed to it so far, in order.
    #[must_use]
    pub fn handed(&self) -> Vec<Guarded> {
        self.handed
            .lock()
            .map(|handed| handed.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Guarding for Kept {
    async fn guard(&self, guarded: &Guarded) -> Result<(), Failure> {
        guard(self, guarded)
    }

    async fn guarding(&self) -> Result<Option<Guarded>, Failure> {
        answered(self.untold, self.enforced())
    }

    async fn certificate(&self) -> Result<Presented, Failure> {
        Ok(Presented {
            fingerprint: String::new(),
        })
    }

    async fn tried(&self) -> Result<Vec<Tried>, Failure> {
        answered(self.unlisted, self.tries.clone())
    }
}

/// `answer`, or that the guard is unreachable where it is `silent`.
fn answered<T>(silent: bool, answer: T) -> Result<T, Failure> {
    if silent {
        return Err(Failure::Unavailable {
            service: "guard".to_owned(),
        });
    }
    Ok(answer)
}

/// How `Kept` answers `guard`.
fn guard(fake: &Kept, guarded: &Guarded) -> Result<(), Failure> {
    crate::noted(&fake.handed, guarded.clone());
    if fake.taking == Taking::Refusing {
        return Err(Failure::Refused {
            service: "guard".to_owned(),
            detail: "no".to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
