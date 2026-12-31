//! A service manager that keeps what it was given, and says what it was asked.
//!
//! The real ones write a file and then ask the platform whether it took, which is
//! two things a test cannot do and does not want to. What a test about hosting is
//! actually asking is what lemonfiber does with the answer — so this holds a map
//! of names to what stands under them, and every case a caller has to handle is
//! reachable by constructing one: a machine with no manager at all, a manager
//! that refuses, a name nothing is installed under, and a name installed against
//! a program that has since gone.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_ports::hosting::{Failure, Held, Host, Hosted, Manager, Placed, Program, Standing};
use tokio::sync::{Notify, Semaphore};

/// Where this fake pretends definitions are kept.
const SOMEWHERE: &str = "/services";

/// A service manager holding whatever it was given.
pub struct Hosting {
    manager: Manager,
    held: Mutex<BTreeMap<String, Held>>,
    refuses: Option<String>,
    /// Why the next placement is refused, and what then stands under its name.
    replacing: Mutex<Option<(String, Held)>>,
    placed: Mutex<Vec<Hosted>>,
    withdrawn: Mutex<Vec<String>>,
    /// Permits to finish a withdrawal, one taken by each.
    permits: Semaphore,
    /// Told each time a withdrawal begins.
    begun: Notify,
    /// Whether the next withdrawal falls over rather than finishing.
    falls_over: AtomicBool,
    /// Each name it will not take back, with why.
    stuck: Mutex<BTreeMap<String, String>>,
    /// Why what is installed cannot be read, where it cannot.
    unread: Mutex<Option<String>>,
    /// Whether what it is given stays stopped.
    idle: AtomicBool,
}

impl Hosting {
    /// A manager of the given kind, holding nothing and agreeing to everything.
    #[must_use]
    pub fn with(manager: Manager) -> Arc<Self> {
        Self::built(manager, None, Semaphore::MAX_PERMITS)
    }

    /// A manager of the given kind whose withdrawals each wait until [`Hosting::open`].
    #[must_use]
    pub fn shut(manager: Manager) -> Arc<Self> {
        Self::built(manager, None, 0)
    }

    fn built(manager: Manager, refuses: Option<String>, permits: usize) -> Arc<Self> {
        Arc::new(Self {
            manager,
            held: Mutex::new(BTreeMap::new()),
            refuses,
            replacing: Mutex::new(None),
            placed: Mutex::new(Vec::new()),
            withdrawn: Mutex::new(Vec::new()),
            permits: Semaphore::new(permits),
            begun: Notify::new(),
            falls_over: AtomicBool::new(false),
            stuck: Mutex::new(BTreeMap::new()),
            unread: Mutex::new(None),
            idle: AtomicBool::new(false),
        })
    }

    /// Lets every withdrawal waiting, and every one after, finish.
    pub fn open(&self) {
        self.permits.add_permits(Semaphore::MAX_PERMITS);
    }

    /// Waits until a withdrawal has begun.
    pub async fn begun(&self) {
        self.begun.notified().await;
    }

    /// Makes the next withdrawal fall over in the middle rather than finish.
    pub fn fall_over(&self) {
        self.falls_over.store(true, Ordering::SeqCst);
    }

    /// Holds `held` under `name` as well.
    pub fn hold(&self, name: &str, held: Held) {
        if let Ok(mut map) = self.held.lock() {
            map.insert(name.to_owned(), held);
        }
    }

    /// Refuses to take `name` back, for `reason`.
    pub fn keep_hold(&self, name: &str, reason: &str) {
        if let Ok(mut stuck) = self.stuck.lock() {
            stuck.insert(name.to_owned(), reason.to_owned());
        }
    }

    /// Makes what is installed unreadable, for `reason`.
    pub fn hide(&self, reason: &str) {
        if let Ok(mut unread) = self.unread.lock() {
            *unread = Some(reason.to_owned());
        }
    }

    /// Makes the next placement refused for `reason`, leaving `held` under its name.
    pub fn refuse_next(&self, reason: &str, held: Held) {
        if let Ok(mut replacing) = self.replacing.lock() {
            *replacing = Some((reason.to_owned(), held));
        }
    }

    /// Leaves everything it is given from now on installed and stopped.
    pub fn start_nothing(&self) {
        self.idle.store(true, Ordering::SeqCst);
    }

    /// A machine whose platform lemonfiber does not configure.
    #[must_use]
    pub fn unsupported() -> Arc<Self> {
        Self::with(Manager::Unsupported)
    }

    /// A manager that refuses everything asked of it, in its own words.
    #[must_use]
    pub fn refusing(manager: Manager, reason: &str) -> Arc<Self> {
        Self::built(manager, Some(reason.to_owned()), Semaphore::MAX_PERMITS)
    }

    /// A manager already holding one name, in the state given.
    #[must_use]
    pub fn holding(manager: Manager, name: &str, held: Held) -> Arc<Self> {
        let one = Self::with(manager);
        if let Ok(mut map) = one.held.lock() {
            map.insert(name.to_owned(), held);
        }
        one
    }

    /// What is installed under a name, as this fake would answer for it.
    #[must_use]
    pub fn installed(name: &str, standing: Standing) -> Held {
        Held {
            standing,
            definition: Some(definition(name)),
            program: Some(Program {
                at: PathBuf::from("/usr/local/bin/lemonfiber"),
                present: true,
            }),
            runs: Some(format!("/usr/local/bin/lemonfiber {name}")),
            arguments: vec![name.to_owned()],
            output: Some(PathBuf::from(format!("/records/{name}.log"))),
        }
    }

    /// What is installed under a name whose program has since gone.
    #[must_use]
    pub fn orphaned(name: &str) -> Held {
        Held {
            program: Some(Program {
                at: PathBuf::from("/gone/lemonfiber"),
                present: false,
            }),
            ..Self::installed(name, Standing::Stopped)
        }
    }

    /// Everything it was asked to install, in the order it was asked.
    #[must_use]
    pub fn placed(&self) -> Vec<Hosted> {
        self.placed
            .lock()
            .map(|placed| placed.clone())
            .unwrap_or_default()
    }

    /// Every name it was asked to take back, in the order it was asked.
    #[must_use]
    pub fn withdrawn(&self) -> Vec<String> {
        self.withdrawn
            .lock()
            .map(|withdrawn| withdrawn.clone())
            .unwrap_or_default()
    }

    /// The failure this fake was built to answer with, where it was built to fail.
    fn refusal(&self) -> Option<Failure> {
        if !self.manager.configurable() {
            return Some(Failure::Unhostable);
        }
        self.refuses.as_ref().map(|reason| Failure::Refused {
            manager: self.manager.named(),
            reason: reason.clone(),
        })
    }
}

/// Where this fake says a name's definition lives.
fn definition(name: &str) -> PathBuf {
    PathBuf::from(format!("{SOMEWHERE}/lemonfiber-{name}"))
}

#[async_trait]
impl Host for Hosting {
    fn manager(&self) -> Manager {
        self.manager
    }

    async fn place(&self, hosted: &Hosted) -> Result<Placed, Failure> {
        placed(self, hosted)
    }

    async fn standing(&self, name: &str) -> Result<Held, Failure> {
        standing_of(self, name)
    }

    async fn installed(&self) -> Result<Vec<String>, Failure> {
        installed(self)
    }

    async fn withdraw(&self, name: &str) -> Result<Vec<PathBuf>, Failure> {
        withdraw(self, name).await
    }
}

/// How `Hosting` answers `withdraw`.
async fn withdraw(fake: &Hosting, name: &str) -> Result<Vec<PathBuf>, Failure> {
    fake.begun.notify_one();
    if let Ok(permit) = fake.permits.acquire().await {
        permit.forget();
    }
    if fake.falls_over.swap(false, Ordering::SeqCst) {
        std::panic::resume_unwind(Box::new("the service manager fell over"));
    }
    withdrawn(fake, name)
}

/// Remember the placement and answer as though it took, unless told to refuse.
fn placed(hosting: &Hosting, hosted: &Hosted) -> Result<Placed, Failure> {
    if let Some(refusal) = hosting.refusal() {
        return Err(refusal);
    }
    let replacing = hosting
        .replacing
        .lock()
        .ok()
        .and_then(|mut next| next.take());
    if let Some((reason, left)) = replacing {
        if let Ok(mut held) = hosting.held.lock() {
            held.insert(hosted.name.clone(), left);
        }
        return Err(Failure::Refused {
            manager: hosting.manager.named(),
            reason,
        });
    }
    crate::noted(&hosting.placed, hosted.clone());
    let definition = definition(&hosted.name);
    let started = !hosting.idle.load(Ordering::SeqCst);
    if let Ok(mut held) = hosting.held.lock() {
        held.insert(
            hosted.name.clone(),
            Held {
                standing: if started {
                    Standing::Running
                } else {
                    Standing::Stopped
                },
                definition: Some(definition.clone()),
                program: Some(Program {
                    at: hosted.program.clone(),
                    present: true,
                }),
                runs: Some(hosted.arguments.join(" ")),
                arguments: hosted.arguments.clone(),
                output: Some(hosted.output.clone()),
            },
        );
    }
    Ok(Placed {
        definition,
        started,
    })
}

/// What this fixture is holding under a name, where the manager can hold anything.
fn standing_of(hosting: &Hosting, name: &str) -> Result<Held, Failure> {
    if !hosting.manager.configurable() {
        return Err(Failure::Unhostable);
    }
    Ok(hosting
        .held
        .lock()
        .ok()
        .and_then(|held| held.get(name).cloned())
        .unwrap_or_else(Held::absent))
}

/// The refusal of `hosting`, in the words given.
fn refused(hosting: &Hosting, reason: String) -> Failure {
    Failure::Refused {
        manager: hosting.manager.named(),
        reason,
    }
}

/// Every name something is installed under, unless told to hide them.
fn installed(hosting: &Hosting) -> Result<Vec<String>, Failure> {
    let unread = hosting.unread.lock().ok().and_then(|why| why.clone());
    if let Some(reason) = unread {
        return Err(refused(hosting, reason));
    }
    let held = hosting.held.lock();
    Ok(held
        .map(|held| held.keys().cloned().collect())
        .unwrap_or_default())
}

/// Forget the name, and hand back the definition it had.
fn withdrawn(hosting: &Hosting, name: &str) -> Result<Vec<PathBuf>, Failure> {
    if let Some(refusal) = hosting.refusal() {
        return Err(refusal);
    }
    let stuck = hosting.stuck.lock().ok();
    if let Some(reason) = stuck.and_then(|all| all.get(name).cloned()) {
        return Err(refused(hosting, reason));
    }
    crate::noted(&hosting.withdrawn, name.to_owned());
    let taken = hosting
        .held
        .lock()
        .ok()
        .and_then(|mut held| held.remove(name))
        .and_then(|held| held.definition);
    Ok(taken.into_iter().collect())
}

#[cfg(test)]
mod tests;
