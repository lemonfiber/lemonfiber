//! One session at an upstream, opened once for all who ask for it at the same time.

use std::future::Future;

use tokio::sync::Mutex;

/// The session an adapter holds at its upstream.
pub struct Session<T> {
    held: Mutex<Option<T>>,
}

impl<T> Default for Session<T> {
    /// None held yet.
    fn default() -> Self {
        Self {
            held: Mutex::new(None),
        }
    }
}

impl<T: Clone + PartialEq> Session<T> {
    /// The session held, unless it is `stale`, the one the upstream just refused; the one
    /// `opening` comes to otherwise, held from now on. Whoever asks while it is opening waits
    /// for it and is answered the same one.
    ///
    /// # Errors
    ///
    /// Why `opening` opened none; none is held then.
    pub async fn open<E>(
        &self,
        stale: Option<&T>,
        opening: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        let mut held = self.held.lock().await;
        if let Some(session) = held.as_ref().filter(|session| Some(*session) != stale) {
            return Ok(session.clone());
        }
        *held = None;
        let session = opening.await?;
        *held = Some(session.clone());
        Ok(session)
    }

    /// Hold none from now on, as where the account it was opened with is another one now.
    pub async fn end(&self) {
        *self.held.lock().await = None;
    }
}

#[cfg(test)]
mod tests;
