//! One note an adapter keeps beneath its configuration directory, readable by the
//! adapter's user alone and replaced whole.

use std::io::{ErrorKind, Write as _};
use std::marker::PhantomData;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

/// Read and written by the adapter's user alone.
const OWNER_ONLY: u32 = 0o600;

/// Where one note of a `T` is kept.
#[derive(Debug)]
pub(crate) struct Beneath<T> {
    configuration: PathBuf,
    file: &'static str,
    noted: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> Beneath<T> {
    /// The note kept in `file` beneath `configuration`.
    pub(crate) fn new(configuration: &Path, file: &'static str) -> Self {
        Self {
            configuration: configuration.to_path_buf(),
            file,
            noted: PhantomData,
        }
    }

    /// The note kept, or nothing where none is.
    ///
    /// # Errors
    ///
    /// Why it could not be read.
    pub(crate) fn read(&self) -> Result<Option<T>, String> {
        let written = match std::fs::read(self.at()) {
            Ok(written) => written,
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(self.named(&why)),
        };
        serde_json::from_slice(&written)
            .map(Some)
            .map_err(|_| format!("{} is not a note this adapter wrote", self.at().display()))
    }

    /// Keep `noted` in place of what is kept.
    ///
    /// # Errors
    ///
    /// Why it could not be written.
    pub(crate) fn write(&self, noted: &T) -> Result<(), String> {
        let staged = self.configuration.join(format!("{}.new", self.file));
        let written = serde_json::to_vec(noted).map_err(|why| why.to_string())?;
        let _ = std::fs::remove_file(&staged);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(OWNER_ONLY)
            .open(&staged)
            .and_then(|mut file| {
                file.write_all(&written)?;
                file.sync_all()
            })
            .and_then(|()| std::fs::rename(&staged, self.at()))
            .and_then(|()| std::fs::File::open(&self.configuration)?.sync_all())
            .map_err(|why| self.named(&why))
    }

    /// Let the note go, where one is kept.
    ///
    /// # Errors
    ///
    /// Why it could not be taken away.
    pub(crate) fn let_go(&self) -> Result<(), String> {
        match std::fs::remove_file(self.at()) {
            Err(why) if why.kind() != ErrorKind::NotFound => Err(self.named(&why)),
            _ => Ok(()),
        }
    }

    /// Where the note is kept.
    fn at(&self) -> PathBuf {
        self.configuration.join(self.file)
    }

    /// `why`, naming the file.
    fn named(&self, why: &std::io::Error) -> String {
        format!("{}: {why}", self.at().display())
    }
}
