//! Which far end is spoken with now: one key, and one program that holds it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

/// The far end spoken with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Live {
    /// The SHA-256 of the public half of its key.
    pub(crate) key: String,
    /// What it drew when it started.
    pub(crate) run: String,
}

/// Which far end is spoken with, and how many connections of it wait.
#[derive(Default)]
pub(crate) struct Standing {
    live: watch::Sender<Option<Live>>,
    waiting: Mutex<usize>,
}

/// A connection of the far end that waits, counted until it is dropped.
pub(crate) struct Holding {
    standing: Arc<Standing>,
    /// Whose it is.
    pub(crate) live: Live,
}

impl Standing {
    /// How many connections wait, held still until what is answered is dropped.
    pub(crate) fn still(&self) -> MutexGuard<'_, usize> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `live` is the far end spoken with.
    pub(crate) fn is(&self, live: &Live) -> bool {
        self.live.borrow().as_ref() == Some(live)
    }

    /// Whether another program than `live` holds its key and is spoken with, `waiting`
    /// connections of it waiting.
    pub(crate) fn taken(&self, live: &Live, waiting: usize) -> bool {
        let other = |now: &Live| now.key == live.key && now.run != live.run;
        waiting > 0 && self.live.borrow().as_ref().is_some_and(other)
    }

    /// One more connection of `live` that waits, which is spoken with from now on.
    pub(crate) fn hold(self: &Arc<Self>, live: Live, waiting: &mut usize) -> Holding {
        if !self.is(&live) {
            self.live.send_replace(Some(live.clone()));
            *waiting = 0;
        }
        *waiting += 1;
        Holding {
            standing: Arc::clone(self),
            live,
        }
    }

    /// Speak with nobody any more unless they hold `key`.
    pub(crate) fn only(&self, key: Option<&str>) {
        self.live.send_if_modified(|live| {
            let known = live.as_ref().map(|live| live.key.as_str());
            let gone = known.is_some() && known != key;
            if gone {
                *live = None;
            }
            gone
        });
    }

    /// Return once `live` is not spoken with any more.
    pub(crate) async fn ended(&self, live: &Live) {
        let mut now = self.live.subscribe();
        while now.borrow_and_update().as_ref() == Some(live) {
            let _ = now.changed().await;
        }
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        let mut waiting = self.standing.still();
        if self.standing.is(&self.live) {
            *waiting = waiting.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests;
