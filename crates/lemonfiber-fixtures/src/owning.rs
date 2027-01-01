//! A part that belongs to whoever claims it first, answering who holds it and a claim as a
//! test scripts it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use lemonfiber_ports::service::{Claim, Failure, Owner, Ownership, Unheld};

/// The name a part that does not answer, or refuses, is reported under.
const SERVICE: &str = "part";

/// What a claim of a part comes to.
#[derive(Clone, Copy)]
enum Claiming {
    /// Refused: a diagnosis claims nothing.
    Refused,
    /// Taken once the upstream restarts.
    OnRestart,
    /// Held by this owner.
    Held(Owner),
}

/// A part answering who holds it and what a claim comes to, counting claims and restarts.
pub struct Part {
    holder: Option<Owner>,
    refusing: bool,
    garbled: Option<&'static str>,
    claiming: Claiming,
    after_restart: Option<Owner>,
    restarts: AtomicUsize,
    claims: AtomicUsize,
    blocking: Option<PathBuf>,
    opting: Opting,
    opt_outs: AtomicUsize,
}

/// What asking a part to opt its account out comes to.
#[derive(Clone)]
enum Opting {
    /// Every opt-out read back as held.
    Held,
    /// These not held.
    Unheld(Vec<Unheld>),
    /// Unsupported: the part is claimed with the plugin's own secret.
    Unsupported,
    /// Not answered.
    Unanswered,
}

impl Part {
    /// A part held by `holder`, not answering where it is nothing, and refusing a claim.
    #[must_use]
    pub const fn answering(holder: Option<Owner>) -> Self {
        Self::new(holder, Claiming::Refused, None)
    }

    /// A part answering, but refusing the credential lemonfiber holds for it when asked who
    /// holds it.
    #[must_use]
    pub const fn refusing() -> Self {
        let mut part = Self::new(None, Claiming::Refused, None);
        part.refusing = true;
        part
    }

    /// A part answering who holds it with `said`, which is no answer, as one still starting
    /// does.
    #[must_use]
    pub const fn garbled(said: &'static str) -> Self {
        let mut part = Self::new(None, Claiming::Refused, None);
        part.garbled = Some(said);
        part
    }

    /// A part held by `holder` that a claim leaves held by `claimed`.
    #[must_use]
    pub const fn held(holder: Owner, claimed: Owner) -> Self {
        Self::new(Some(holder), Claiming::Held(claimed), None)
    }

    /// An open part that takes a claim once it restarts, held by `after` from then.
    #[must_use]
    pub const fn taken_on_restart(after: Owner) -> Self {
        Self::new(Some(Owner::Open), Claiming::OnRestart, Some(after))
    }

    /// The same part, that on being claimed puts a directory where the file at `path` was.
    #[must_use]
    pub fn blocking(self, path: PathBuf) -> Self {
        Self {
            blocking: Some(path),
            ..self
        }
    }

    /// The same part, answering that the outside service does not hold `unheld`.
    #[must_use]
    pub fn unheld(self, unheld: Vec<Unheld>) -> Self {
        Self {
            opting: Opting::Unheld(unheld),
            ..self
        }
    }

    /// The same part, claimed with the plugin's own secret, so it keeps no opt-out.
    #[must_use]
    pub fn opting_unsupported(self) -> Self {
        Self {
            opting: Opting::Unsupported,
            ..self
        }
    }

    /// The same part, not answering whether its opt-outs are held.
    #[must_use]
    pub fn opting_unanswered(self) -> Self {
        Self {
            opting: Opting::Unanswered,
            ..self
        }
    }

    /// How many times it has been asked to opt its account out.
    #[must_use]
    pub fn opt_outs(&self) -> usize {
        self.opt_outs.load(Ordering::Relaxed)
    }

    /// Restart it, so it answers as it does once its upstream has started again.
    pub fn restart(&self) {
        self.restarts.fetch_add(1, Ordering::Relaxed);
    }

    /// How many times it has been restarted.
    #[must_use]
    pub fn restarts(&self) -> usize {
        self.restarts.load(Ordering::Relaxed)
    }

    /// How many times it has been claimed.
    #[must_use]
    pub fn claims(&self) -> usize {
        self.claims.load(Ordering::Relaxed)
    }

    const fn new(holder: Option<Owner>, claiming: Claiming, after_restart: Option<Owner>) -> Self {
        Self {
            holder,
            refusing: false,
            garbled: None,
            claiming,
            after_restart,
            restarts: AtomicUsize::new(0),
            claims: AtomicUsize::new(0),
            blocking: None,
            opting: Opting::Held,
            opt_outs: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl Ownership for Part {
    async fn owner(&self) -> Result<Owner, Failure> {
        owner(self)
    }

    async fn claimed_by(&self) -> Result<Option<String>, Failure> {
        Ok(None)
    }

    async fn claim(&self) -> Result<Claim, Failure> {
        claim(self)
    }

    async fn opt_out(&self) -> Result<Vec<Unheld>, Failure> {
        opt_out(self)
    }
}

/// How `Part` answers `opt_out`.
fn opt_out(fake: &Part) -> Result<Vec<Unheld>, Failure> {
    fake.opt_outs.fetch_add(1, Ordering::Relaxed);
    match &fake.opting {
        Opting::Held => Ok(Vec::new()),
        Opting::Unheld(unheld) => Ok(unheld.clone()),
        Opting::Unsupported => Err(Failure::Unsupported {
            service: SERVICE.to_owned(),
            detail: "it is held with no outside account".to_owned(),
            behind: None,
        }),
        Opting::Unanswered => Err(Failure::Unavailable {
            service: SERVICE.to_owned(),
        }),
    }
}

/// How `Part` answers `owner`.
fn owner(fake: &Part) -> Result<Owner, Failure> {
    if fake.refusing {
        return Err(Failure::Unauthorised {
            service: SERVICE.to_owned(),
        });
    }
    if let Some(said) = fake.garbled {
        return Err(Failure::Refused {
            service: SERVICE.to_owned(),
            detail: said.to_owned(),
        });
    }
    let holder = match fake.after_restart {
        Some(after) if fake.restarts() > 0 => Some(after),
        _ => fake.holder,
    };
    holder.ok_or_else(|| Failure::Unavailable {
        service: SERVICE.to_owned(),
    })
}

/// How `Part` answers `claim`.
fn claim(fake: &Part) -> Result<Claim, Failure> {
    fake.claims.fetch_add(1, Ordering::Relaxed);
    if let Some(blocking) = &fake.blocking {
        let _ = std::fs::remove_file(blocking);
        let _ = std::fs::create_dir_all(blocking);
    }
    match fake.claiming {
        Claiming::Refused => Err(Failure::Refused {
            service: SERVICE.to_owned(),
            detail: "a diagnosis claims nothing".to_owned(),
        }),
        Claiming::OnRestart => Ok(Claim::ON_RESTART),
        Claiming::Held(claimed) => Ok(Claim::Held(claimed)),
    }
}

#[cfg(test)]
mod tests;
