//! What a request service finishes its setup with: a credential made only once the
//! request service is found to need setting up.

use super::State;
use crate::ports::service::Credential;

/// The credential a request service finishes its setup with, made only once the request
/// service is found to need setting up, and kept or withdrawn by whether it took it.
#[async_trait::async_trait]
pub trait Handing: Send + Sync {
    /// The credential `configure_identity` carries.
    ///
    /// # Errors
    ///
    /// The state the identity rests in where none could be made.
    async fn made(&self) -> Result<Option<Credential>, State>;

    /// What `made` answered, kept where the request service took it and withdrawn where
    /// it did not.
    ///
    /// # Errors
    ///
    /// The state the identity rests in where it could be neither.
    async fn kept(&self, took: bool) -> Result<(), State>;
}

/// A credential `configure_identity` carries as it is, made before the setup began.
pub struct Carried(pub Option<Credential>);

#[async_trait::async_trait]
impl Handing for Carried {
    async fn made(&self) -> Result<Option<Credential>, State> {
        Ok(self.0.clone())
    }

    async fn kept(&self, _took: bool) -> Result<(), State> {
        Ok(())
    }
}
