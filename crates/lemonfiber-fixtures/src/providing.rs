//! A download client's usenet accounts and an aggregator's indexers, answered as a test
//! gives them.

use std::time::SystemTime;

use async_trait::async_trait;
use std::sync::{Mutex, PoisonError};

use lemonfiber_ports::service::{
    Failure, IndexerUse, Indexers, ProviderAt, ProviderLogin, Standing, UsenetAccount,
    UsenetAccounts,
};

/// A download client answering with the accounts it was given, or as one not answering
/// where it was given a failure.
pub struct Accounts(Result<Vec<UsenetAccount>, Failure>);

impl Accounts {
    /// A client answering as `answer` says.
    #[must_use]
    pub const fn answering(answer: Result<Vec<UsenetAccount>, Failure>) -> Self {
        Self(answer)
    }
}

#[async_trait]
impl UsenetAccounts for Accounts {
    async fn accounts(&self) -> Result<Vec<UsenetAccount>, Failure> {
        accounts(self)
    }
    async fn set_provider(&self, _login: &ProviderLogin, _connections: u32) -> Result<(), Failure> {
        accounts(self).map(|_| ())
    }
}

/// A Usenet client holding its accounts in memory and taking a login as `set_provider`
/// says a client takes one, recording every login it is handed; scripted to refuse,
/// to answer `unsupported`, to take a login and hold none of it, or to answer no read.
#[derive(Default)]
pub struct Provided {
    held: Mutex<Vec<UsenetAccount>>,
    told: Mutex<Vec<ProviderLogin>>,
    failing: Option<fn() -> Failure>,
    ignoring: bool,
    unreadable: bool,
}

/// An account held at `at`, enabled, with nothing pulled from it yet.
#[must_use]
pub fn held_at(name: &str, at: ProviderAt) -> UsenetAccount {
    UsenetAccount {
        name: name.to_owned(),
        enabled: true,
        quota: None,
        downloaded: 0,
        daily: Vec::new(),
        expires_on: None,
        standing: None,
        at: Some(at),
    }
}

impl Provided {
    /// A client holding `held`.
    #[must_use]
    pub fn with(held: Vec<UsenetAccount>) -> Self {
        Self {
            held: Mutex::new(held),
            ..Self::default()
        }
    }

    /// The same client, answering every write with what `failure` makes.
    #[must_use]
    pub fn failing(self, failure: fn() -> Failure) -> Self {
        Self {
            failing: Some(failure),
            ..self
        }
    }

    /// The same client, taking every login and holding none of it.
    #[must_use]
    pub fn ignoring(self) -> Self {
        Self {
            ignoring: true,
            ..self
        }
    }

    /// The same client, taking every write and answering no read.
    #[must_use]
    pub fn unreadable(self) -> Self {
        Self {
            unreadable: true,
            ..self
        }
    }

    /// Every login it was handed, in order.
    #[must_use]
    pub fn told(&self) -> Vec<ProviderLogin> {
        self.told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Every account it holds now.
    #[must_use]
    pub fn holds(&self) -> Vec<UsenetAccount> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl UsenetAccounts for Provided {
    async fn accounts(&self) -> Result<Vec<UsenetAccount>, Failure> {
        read(self)
    }
    async fn set_provider(&self, login: &ProviderLogin, connections: u32) -> Result<(), Failure> {
        provide(self, login, connections)
    }
}

/// How `Provided` answers `accounts`.
fn read(fake: &Provided) -> Result<Vec<UsenetAccount>, Failure> {
    if fake.unreadable {
        return Err(Failure::Unavailable {
            service: "sabnzbd".to_owned(),
        });
    }
    Ok(fake.holds())
}

/// How `Provided` answers `set_provider`: an account it adds is set to open `connections`.
fn provide(fake: &Provided, login: &ProviderLogin, connections: u32) -> Result<(), Failure> {
    if let Some(failure) = fake.failing {
        return Err(failure());
    }
    fake.told
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(login.clone());
    if fake.ignoring {
        return Ok(());
    }
    let mut held = fake.held.lock().unwrap_or_else(PoisonError::into_inner);
    match held
        .iter_mut()
        .find(|account| account.at.as_ref().is_some_and(|at| at.is_at(&login.host)))
    {
        Some(account) => account.at = Some(login.at()),
        None => held.push(UsenetAccount {
            standing: Some(Standing {
                ready: 0,
                configured: u64::from(connections),
                serving: true,
                trouble: None,
            }),
            ..held_at(&login.host, login.at())
        }),
    }
    Ok(())
}

/// How `Accounts` answers `accounts`.
fn accounts(fake: &Accounts) -> Result<Vec<UsenetAccount>, Failure> {
    match &fake.0 {
        Ok(accounts) => Ok(accounts.clone()),
        Err(_) => Err(Failure::Unavailable {
            service: "sabnzbd".to_owned(),
        }),
    }
}

/// An aggregator answering with the indexers it was given, or as one not answering where it
/// was given a failure.
pub struct Indexed(Result<Vec<IndexerUse>, Failure>);

impl Indexed {
    /// An aggregator answering as `answer` says.
    #[must_use]
    pub const fn answering(answer: Result<Vec<IndexerUse>, Failure>) -> Self {
        Self(answer)
    }
}

#[async_trait]
impl Indexers for Indexed {
    async fn indexers(&self, _now: SystemTime) -> Result<Vec<IndexerUse>, Failure> {
        indexers(self, _now)
    }
}

/// How `Indexed` answers `indexers`.
fn indexers(fake: &Indexed, _now: SystemTime) -> Result<Vec<IndexerUse>, Failure> {
    match &fake.0 {
        Ok(indexers) => Ok(indexers.clone()),
        Err(_) => Err(Failure::Unavailable {
            service: "prowlarr".to_owned(),
        }),
    }
}
