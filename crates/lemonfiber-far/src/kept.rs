//! What the far end keeps on its machine: what it was joined with, and its own key.

use std::io;
use std::path::{Path, PathBuf};

use lemonfiber_pinned::sha256;
use lemonfiber_ports::random::Random;
use serde::{Deserialize, Serialize};

use crate::code::Code;
use crate::hexadecimal;

/// The file it is kept in.
const FILE: &str = "joined.json";

/// How many random bytes the key is made of.
const KEY: usize = 32;

/// What it was joined with.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Joined {
    /// The SHA-256 of the secret it was joined with.
    with: String,
    /// That secret, until the stack took the key.
    pub(crate) secret: Option<String>,
    /// Where the stack is called.
    pub stack: String,
    /// The SHA-256 of the certificate the stack presents there.
    pub certificate: String,
    /// The one server requests are carried to.
    pub server: String,
    /// Its key, none once the stack no longer wants it.
    pub key: Option<String>,
}

impl Joined {
    /// Whether the stack took its key.
    pub(crate) const fn taken(&self) -> bool {
        self.key.is_some() && self.secret.is_none()
    }
}

/// Where the far end keeps what it was joined with.
#[derive(Debug, Clone)]
pub struct Keeping {
    directory: PathBuf,
}

impl Keeping {
    /// What is kept in `directory`.
    #[must_use]
    pub fn within(directory: &Path) -> Self {
        Self {
            directory: directory.to_path_buf(),
        }
    }

    /// What it was joined with, and nothing where it never was.
    ///
    /// # Errors
    ///
    /// Where that is there and cannot be read.
    pub fn joined(&self) -> io::Result<Option<Joined>> {
        match std::fs::read(self.directory.join(FILE)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Join with `code`, keeping a key the same stack already took, and going on as it was
    /// where it joined with that very code before.
    ///
    /// # Errors
    ///
    /// Where no key can be made, or it cannot be kept.
    pub fn join(&self, code: &Code, random: &dyn Random) -> io::Result<Joined> {
        let with = sha256(code.secret.as_bytes());
        let before = self.joined()?;
        if let Some(same) = before.as_ref().filter(|before| before.with == with) {
            return Ok(same.clone());
        }
        let key = before
            .filter(|before| before.certificate == code.certificate)
            .and_then(|before| before.key)
            .or_else(|| random.bytes(KEY).map(|bytes| hexadecimal(&bytes)))
            .ok_or_else(|| io::Error::other("this machine gave no random key"))?;
        let joined = Joined {
            with,
            stack: code.stack.clone(),
            certificate: code.certificate.clone(),
            server: code.server.clone(),
            key: Some(key),
            secret: Some(code.secret.clone()),
        };
        self.keep(&joined)?;
        Ok(joined)
    }

    /// Keep that the stack took the key of `joined`.
    ///
    /// # Errors
    ///
    /// Where that cannot be kept.
    pub(crate) fn took(&self, joined: &mut Joined) -> io::Result<()> {
        joined.secret = None;
        self.keep(joined)
    }

    /// Throw the key of `joined` away.
    ///
    /// # Errors
    ///
    /// Where it cannot be.
    pub(crate) fn left(&self, joined: &mut Joined) -> io::Result<()> {
        (joined.key, joined.secret) = (None, None);
        self.keep(joined)
    }

    fn keep(&self, joined: &Joined) -> io::Result<()> {
        lemonfiber_platform::fs::private_directory(&self.directory, true)?;
        let bytes = serde_json::to_vec(joined)?;
        lemonfiber_platform::fs::write_owner_only(&self.directory.join(FILE), &bytes)
    }
}

#[cfg(test)]
mod tests;
