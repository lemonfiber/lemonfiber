//! The FIDO Metadata Service's file as a test signs one, read as the core reads it.

pub(crate) use lemonfiber_fixtures::metadata::{entry, now, payload, Service};

use crate::device_keys::metadata::{read_under, Metadata, Unread, SIGNER};

/// The service as the core knows it: signing as [`SIGNER`], and read under its own root.
pub(crate) trait Serving: Sized {
    /// A service signing as [`SIGNER`] until 2039.
    fn the_service() -> Option<Self>;

    /// `file` read under this service's root at [`now`].
    fn read(&self, file: &str) -> Result<Metadata, Unread>;
}

impl Serving for Service {
    fn the_service() -> Option<Self> {
        Self::signing_as(SIGNER, 2039)
    }

    fn read(&self, file: &str) -> Result<Metadata, Unread> {
        read_under(file, now(), &self.root)
    }
}
