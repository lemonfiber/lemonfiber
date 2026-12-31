//! One session at an upstream, opened once for all who ask for it at the same time.

use std::collections::hash_map::RandomState;
use std::future::Future;

use tokio::sync::Mutex;

/// The session an adapter holds at its upstream, for the one account it was opened with. It says
/// nothing of another account, so none is ever answered it.
pub struct Session<T> {
    marks: RandomState,
    held: Mutex<Option<Opened<T>>>,
}

struct Opened<T> {
    /// What stands for the account it was opened with.
    by: u64,
    session: T,
}

impl<T> Default for Session<T> {
    /// None held yet.
    fn default() -> Self {
        Self {
            marks: RandomState::new(),
            held: Mutex::new(None),
        }
    }
}

impl<T: Clone + PartialEq> Session<T> {
    /// The session held, where it was opened with `account` and is not `stale`, the one the
    /// upstream just refused; the one `opening` comes to otherwise, which signs in with
    /// `account`, held from now on. Whoever asks with the same account while it is opening
    /// waits for it and is answered the same one.
    ///
    /// # Errors
    ///
    /// Why `opening` opened none; none is held then.
    pub async fn open<E>(
        &self,
        account: &[&str],
        stale: Option<&T>,
        opening: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        let by = super::marked(&self.marks, account);
        let mut held = self.held.lock().await;
        let standing = held
            .as_ref()
            .filter(|opened| opened.by == by && Some(&opened.session) != stale);
        if let Some(opened) = standing {
            return Ok(opened.session.clone());
        }
        *held = None;
        let session = opening.await?;
        *held = Some(Opened {
            by,
            session: session.clone(),
        });
        Ok(session)
    }

    /// Hold none from now on.
    pub async fn end(&self) {
        *self.held.lock().await = None;
    }
}

#[cfg(test)]
mod tests;
