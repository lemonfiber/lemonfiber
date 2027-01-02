//! What an act did with the files services kept in volumes nobody named, noted while it runs.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use crate::model::{CarriedOver, LeftOut};

/// What an act did with the files services kept in volumes nobody named, kept while it runs.
#[derive(Debug, Default)]
pub struct Carrying(Mutex<Noted>);

/// What was noted so far.
#[derive(Debug, Default)]
struct Noted {
    /// What was done.
    over: CarriedOver,
    /// Each service a start leaves out: one whose files could not be carried over and that has no
    /// container, or one that cannot be started any more, and what runs in its network.
    absent: BTreeSet<String>,
    /// Whether the operator said that such files stay where they are.
    is_let_be: bool,
    /// Each service that ran in the network of one the act replaces, before it was stopped to
    /// copy its files.
    beside: BTreeSet<String>,
}

impl Carrying {
    /// Note `over` beside what was noted before.
    pub(crate) fn noted(&self, over: CarriedOver) {
        self.with(|noted| {
            let before = std::mem::take(&mut noted.over);
            noted.over = before.and(over);
        });
    }

    /// Note that no start names `service`.
    pub(crate) fn left_out(&self, service: &str) {
        self.with(|noted| noted.absent.insert(service.to_owned()));
    }

    /// Each service no start names.
    pub(crate) fn absent(&self) -> BTreeSet<String> {
        self.with(|noted| noted.absent.clone())
    }

    /// Note that each of `services` ran in the network of one the act replaces.
    pub(crate) fn ran_beside(&self, services: &[String]) {
        self.with(|noted| noted.beside.extend(services.iter().cloned()));
    }

    /// Each service that ran in the network of one the act replaces.
    pub(crate) fn beside(&self) -> BTreeSet<String> {
        self.with(|noted| noted.beside.clone())
    }

    /// Leave the files where they are for the rest of this act, as the operator said.
    pub(crate) fn let_be(&self) {
        self.with(|noted| noted.is_let_be = true);
    }

    /// Whether the files are left where they are.
    pub(crate) fn lets_be(&self) -> bool {
        self.with(|noted| noted.is_let_be)
    }

    /// What was noted, and nothing of it any more.
    pub(crate) fn taken(&self) -> CarriedOver {
        self.with(|noted| std::mem::take(&mut noted.over))
    }

    /// Each service noted as left as it was or not started.
    pub(crate) fn left(&self) -> Vec<LeftOut> {
        self.with(|noted| noted.over.left_out.clone())
    }

    /// `asked` of what was noted.
    fn with<T>(&self, asked: impl FnOnce(&mut Noted) -> T) -> T {
        asked(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
