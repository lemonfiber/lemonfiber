//! The keys a phone or a browser proves the operator with, as the command line asks
//! about them.

use std::path::PathBuf;

use clap::{Args, Subcommand};

/// What `device-key` was asked for.
#[derive(Debug, Args)]
pub struct RawDeviceKey {
    /// What to do.
    #[command(subcommand)]
    pub action: DeviceKeyCommand,
}

/// What to do about device keys here: a phone or a browser registers its own.
#[derive(Debug, Subcommand)]
pub enum DeviceKeyCommand {
    /// Import the authenticator metadata a browser's key is read against.
    ///
    /// The file the FIDO Alliance's Metadata Service publishes, as you downloaded it from
    /// <https://mds3.fidoalliance.org/>. Its signature is verified against the `GlobalSign`
    /// root certificate this build ships before anything is kept; it replaces the file
    /// kept, and every device key it says a compromised model made is revoked. Nothing is
    /// fetched.
    Metadata {
        /// The file, as it was downloaded.
        file: PathBuf,
    },
}
