//! The drive a stack's data lives on, as each look at it finds it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_ports::filesystem::{Presence, Volume};

/// A drive answering each look with the next reading a test scripted.
pub struct Drive {
    readings: Vec<Presence>,
    /// What every look past the script finds, or the last reading again where unsaid.
    after: Option<Presence>,
    looked: AtomicUsize,
    /// What goes with it once it is found gone.
    taking: Option<PathBuf>,
    /// How long the first look takes.
    at_first: Duration,
    /// How long every look after the first takes.
    slowly: Duration,
    /// The drive answering for a path of its own.
    beside: Option<(PathBuf, Box<Drive>)>,
}

impl Drive {
    /// Each of `readings` in turn, then gone once they run out.
    #[must_use]
    pub fn playing(readings: Vec<Presence>) -> Self {
        Self::reading(readings, Some(Presence::Gone))
    }

    /// Each of `readings` in turn, then the last of them for good; gone where there are
    /// none.
    #[must_use]
    pub fn settling(readings: Vec<Presence>) -> Self {
        Self::reading(readings, None)
    }

    /// Taking what is at `path` along the first time it is found gone.
    #[must_use]
    pub fn taking(mut self, path: &Path) -> Self {
        self.taking = Some(path.to_path_buf());
        self
    }

    /// Answering its first look at once and each one after it only after `wait`.
    #[must_use]
    pub fn slowing(mut self, wait: Duration) -> Self {
        self.slowly = wait;
        self
    }

    /// Answering its first look only after `wait`, and each one after it at once.
    #[must_use]
    pub fn starting(mut self, wait: Duration) -> Self {
        self.at_first = wait;
        self
    }

    /// With `other` answering every look at `path`.
    #[must_use]
    pub fn beside(mut self, path: &Path, other: Self) -> Self {
        self.beside = Some((path.to_path_buf(), Box::new(other)));
        self
    }

    /// How many times it was looked at.
    #[must_use]
    pub fn looked(&self) -> usize {
        self.looked.load(Ordering::SeqCst)
    }

    fn reading(readings: Vec<Presence>, after: Option<Presence>) -> Self {
        Self {
            readings,
            after,
            looked: AtomicUsize::new(0),
            taking: None,
            at_first: Duration::ZERO,
            slowly: Duration::ZERO,
            beside: None,
        }
    }

    /// The drive that answers for `path`.
    fn at(&self, path: &Path) -> &Self {
        match &self.beside {
            Some((theirs, other)) if theirs == path => other,
            _ => self,
        }
    }
}

#[async_trait]
impl Volume for Drive {
    async fn presence(&self, path: &Path) -> Presence {
        looked_at(self.at(path)).await
    }
}

/// How `drive` answers its next look.
async fn looked_at(drive: &Drive) -> Presence {
    let at = drive.looked.fetch_add(1, Ordering::SeqCst);
    let wait = if at == 0 {
        drive.at_first
    } else {
        drive.slowly
    };
    if !wait.is_zero() {
        tokio::time::sleep(wait).await;
    }
    let read = drive
        .readings
        .get(at)
        .copied()
        .or(drive.after)
        .or_else(|| drive.readings.last().copied())
        .unwrap_or(Presence::Gone);
    if let (Presence::Gone, Some(path)) = (read, &drive.taking) {
        let _ = tokio::fs::remove_dir_all(path).await;
    }
    read
}

/// A machine whose system disk holds every directory but those beneath a mount of its own.
#[derive(Default)]
pub struct Mounts(Mutex<BTreeMap<PathBuf, Presence>>);

impl Mounts {
    /// With a mount at `point`, every look beneath it answered with `found`.
    #[must_use]
    pub fn mounted(self: &Arc<Self>, point: &str, found: Presence) -> Arc<Self> {
        if let Ok(mut mounts) = self.0.lock() {
            mounts.insert(PathBuf::from(point), found);
        }
        Arc::clone(self)
    }

    /// The mount at `point` gone, its directory left on the system disk.
    pub fn unmounted(&self, point: &str) {
        if let Ok(mut mounts) = self.0.lock() {
            mounts.remove(Path::new(point));
        }
    }
}

#[async_trait]
impl Volume for Mounts {
    async fn presence(&self, path: &Path) -> Presence {
        self.0
            .lock()
            .ok()
            .and_then(|mounts| {
                let above = path.ancestors().find_map(|one| mounts.get(one));
                above.copied()
            })
            .unwrap_or(Presence::On(1))
    }
}
