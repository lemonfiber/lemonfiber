//! A throwaway copy of a service's starting files, taken off the disk when it is dropped.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use lemonfiber_manifest::container::RecordedWith;
use lemonfiber_platform::fs;

use crate::ports::random::Random;
use crate::project::entry::CONFIGURATION_TREE;
use walked::{linkless, read, unkind, unread, Reached, STARTING};

mod walked;

pub(crate) use walked::{sourced, tree, unlinked};

/// The most starting files one service may ship.
pub(crate) const MOST_FILES: usize = 64;

/// The most bytes one service's starting files may weigh in all.
pub(crate) const MOST_BYTES: u64 = 1024 * 1024;

/// What each throwaway directory's name begins with.
const NAMED: &str = "lemonfiber-proof-";

/// Told apart across the copies one process makes.
static COUNTED: AtomicU64 = AtomicU64::new(0);

/// Where a service's starting files are: beneath a plugin's source, under its id.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Starting<'a> {
    /// The plugin's own source.
    pub(crate) root: &'a Path,
    /// The service whose files they are.
    pub(crate) service: &'a str,
}

impl Starting<'_> {
    /// The directory they are in.
    fn at(&self) -> PathBuf {
        self.root.join(CONFIGURATION_TREE).join(self.service)
    }
}

/// The digest of a service's starting files, `sha256:<hex>` over one line per file,
/// sorted by path, each the file's SHA-256, two spaces and its path.
pub(crate) fn digest(starting: Option<Starting<'_>>) -> Result<String, String> {
    let mut lines = String::new();
    for (path, bytes) in held(starting)? {
        lines.push_str(&hex(&bytes));
        lines.push_str("  ");
        lines.push_str(&path);
        lines.push('\n');
    }
    Ok(format!("sha256:{}", hex(lines.as_bytes())))
}

/// Keep a copy of a service's starting files beneath `root`, where they are found as
/// [`Starting`] finds a plugin's own, in place of any copy kept there before.
pub(crate) fn keep(from: Starting<'_>, root: &Path) -> Result<(), String> {
    let files = held(Some(from))?;
    let into = Starting {
        root,
        service: from.service,
    }
    .at();
    let _ = std::fs::remove_dir_all(&into);
    fs::shared_directory(&into)
        .and_then(|()| {
            files
                .iter()
                .try_for_each(|(path, bytes)| put(&into.join(path), bytes))
        })
        .map_err(|why| unmade(&into, &why))
}

/// `bytes` written at `at`, its directory made where it is not there.
fn put(at: &Path, bytes: &[u8]) -> std::io::Result<()> {
    at.parent()
        .map_or(Ok(()), fs::shared_directory)
        .and_then(|()| fs::write_shared(at, bytes))
}

/// The SHA-256 of `bytes`, in lower-case hexadecimal.
fn hex(bytes: &[u8]) -> String {
    crate::secret::render(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

/// A copy of a service's starting files, removed when dropped.
#[derive(Debug)]
pub(crate) struct Throwaway {
    root: PathBuf,
    copy: PathBuf,
    minted: BTreeMap<String, String>,
    weight: (usize, u64),
}

impl Throwaway {
    /// A fresh copy of the files at `starting`, or an empty directory where there are none,
    /// each secret they name written as a value minted from `random` for this copy alone
    /// where it is declared minted, as its stand-in where it declares one, and empty where
    /// it is declared neither, as the running stack gives it none.
    pub(crate) fn of(starting: Option<Starting<'_>>, random: &dyn Random) -> Result<Self, String> {
        Self::beneath(&lemonfiber_platform::beneath::temporary(), starting, random)
    }

    /// The same for a recording, each file `replaced` names by its path among them written
    /// from the file beneath the plugin's source it names in place of the one shipped there.
    pub(crate) fn recording(
        starting: Starting<'_>,
        replaced: &BTreeMap<String, String>,
        random: &dyn Random,
    ) -> Result<Self, String> {
        Self::holding(
            &lemonfiber_platform::beneath::temporary(),
            replacing(starting, replaced)?,
            Some(starting),
            random,
            BTreeMap::new(),
        )
    }

    /// The same, each secret `beside` wrote written as the same value, and each other secret
    /// the files name minted from `random`: a second instance of the service `beside` is a
    /// copy of, holding what it holds.
    pub(crate) fn alongside(
        starting: Starting<'_>,
        replaced: &BTreeMap<String, String>,
        random: &dyn Random,
        beside: &Self,
    ) -> Result<Self, String> {
        Self::holding(
            &lemonfiber_platform::beneath::temporary(),
            replacing(starting, replaced)?,
            Some(starting),
            random,
            beside.minted.clone(),
        )
    }

    /// A fresh copy of the files at `starting` in a directory of its own beneath `temp`.
    fn beneath(
        temp: &Path,
        starting: Option<Starting<'_>>,
        random: &dyn Random,
    ) -> Result<Self, String> {
        Self::holding(temp, held(starting)?, starting, random, BTreeMap::new())
    }

    /// A copy of `files`, read for the service `starting` names, in a directory of its own
    /// beneath `temp`, each secret `kept` names written as the value it keeps.
    fn holding(
        temp: &Path,
        files: Vec<(String, Vec<u8>)>,
        starting: Option<Starting<'_>>,
        random: &dyn Random,
        kept: BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let minting = RefCell::new(kept);
        let shapes = starting
            .as_ref()
            .map(|starting| crate::plugin::seeding::shapes(starting.root))
            .unwrap_or_default();
        let value = |secret: &str| {
            let mut minted = minting.borrow_mut();
            if let Some(held) = minted.get(secret) {
                return Some(String::clone(held));
            }
            let fresh = if shapes.mints(secret) {
                shapes.minted(random, secret)?
            } else {
                match shapes.stood_in(secret) {
                    Some(RecordedWith::Minted) => {
                        crate::plugin::seeding::stand_in(random, &RecordedWith::Minted)?
                    }
                    Some(RecordedWith::Constant(constant)) => return Some(constant.text()),
                    None => return Some(String::new()),
                }
            };
            minted.insert(secret.to_owned(), fresh.clone());
            Some(fresh)
        };
        let files = files
            .into_iter()
            .map(|(path, bytes)| {
                crate::plugin::seeding::written(&bytes, &value, random).map(|bytes| (path, bytes))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let minted = minting.into_inner();
        let weight = (
            files.len(),
            files.iter().map(|(_, bytes)| bytes.len() as u64).sum(),
        );
        swept(temp, std::time::SystemTime::now());
        let root = temp.join(format!(
            "{NAMED}{}-{}",
            std::process::id(),
            COUNTED.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root)
            .and_then(|()| {
                let made = Self {
                    copy: root.join(CONFIGURATION_TREE),
                    root: root.clone(),
                    minted,
                    weight,
                };
                let filled = fs::set_mode_at(&made.root, fs::OWNER_DIRECTORY)
                    .and_then(|()| made.filled(&files));
                filled.map(|()| made)
            })
            .map_err(|why| unmade(&root, &why))
    }

    /// The directory the copy is in.
    pub(crate) fn path(&self) -> &Path {
        &self.copy
    }

    /// Each secret the copy's files name, with the value written for it.
    pub(crate) fn written(&self) -> impl Iterator<Item = (&str, &str)> {
        self.minted
            .iter()
            .map(|(secret, value)| (secret.as_str(), value.as_str()))
    }

    /// Every value minted for the copy, which whatever ran with it is to be scrubbed of.
    pub(crate) fn made(&self) -> impl Iterator<Item = &str> {
        self.minted.values().map(String::as_str)
    }

    /// Where `named` lies beside the copy.
    pub(crate) fn beside(&self, named: &Path) -> PathBuf {
        self.root.join(named)
    }

    /// A further empty directory beside the copy, open to whoever the service is, and
    /// removed with it.
    pub(crate) fn emptied(&self, named: &Path) -> Result<PathBuf, String> {
        let at = self.beside(named);
        std::fs::create_dir(&at)
            .and_then(|()| fs::set_mode_at(&at, fs::SHARED_DIRECTORY))
            .map(|()| at.clone())
            .map_err(|why| unmade(&at, &why))
    }

    /// The file `named` beneath the copy, and each directory between, made readable by
    /// whoever the service runs as, which the copy's owner-only directory keeps from anybody
    /// else on the machine.
    pub(crate) fn readable(&self, named: &str) -> Result<(), String> {
        let at = self.copy.join(named);
        let mut between = at.parent();
        while let Some(directory) = between.filter(|directory| *directory != self.copy) {
            reopened(directory, 0o755)?;
            between = directory.parent();
        }
        reopened(&at, fs::SHARED_FILE)
    }

    /// `text` held at `named` directly beneath the copy, readable by its owner alone,
    /// written new in place of whatever was there and through no link.
    pub(crate) fn hold(&self, named: &str, text: &str) -> Result<(), String> {
        use std::io::Write as _;
        let at = self.copy.join(named);
        let _ = std::fs::remove_file(&at);
        fs::owner_only(std::fs::File::options().write(true).create_new(true))
            .open(&at)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(|why| unmade(&at, &why))
    }

    /// The uid and gid that own the copy, which is whoever made it; nobody where the
    /// platform names no owner.
    pub(crate) fn owner(&self) -> Option<(u32, u32)> {
        let made = std::fs::metadata(&self.root).ok()?;
        fs::owned(&made).map(|owned| (owned.uid, owned.gid))
    }

    /// A file at `relative` beneath the copy, as whatever ran with it left it: read
    /// through no link, from nothing but a file beneath the copy, and none where it is not
    /// there yet.
    pub(crate) fn wrote(&self, relative: &Path) -> Result<Option<Vec<u8>>, String> {
        let named = relative.display().to_string();
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|step| matches!(step, std::path::Component::Normal(_)))
        {
            return Err(format!("{named} is not a path beneath the starting files"));
        }
        let at = self.copy.join(relative);
        let parent = at.parent().unwrap_or(&self.copy);
        if linkless(&self.copy, parent, &STARTING)? == Reached::Absent {
            return Ok(None);
        }
        match std::fs::symlink_metadata(&at) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(unread(&at, &why)),
            Ok(kind) if !kind.is_file() => return Err(unkind(&named)),
            Ok(_) => {}
        }
        let bytes = read(&at, &self.copy, &named, MOST_BYTES, &STARTING)?;
        if bytes.len() as u64 > MOST_BYTES {
            return Err(format!("{named} passes {MOST_BYTES} bytes"));
        }
        Ok(Some(bytes))
    }

    /// Each of `files`, read from its path beneath the plugin's source at `root`, written as
    /// it is at the path it is laid at beneath the copy; refused where a starting file
    /// already lies there, where a file is not there, is reached through a link or is not a
    /// plain file, or where they and the starting files pass the starting files' bounds.
    pub(crate) fn recorded(
        &self,
        root: &Path,
        files: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let (mut counted, mut weight) = self.weight;
        let mut read_in = Vec::new();
        for (path, file) in files {
            let bytes = sourced(root, file, path, MOST_BYTES.saturating_sub(weight))?;
            if std::fs::symlink_metadata(self.copy.join(path)).is_ok() {
                return Err(format!(
                    "{path} is a starting file already, and a recorded file is laid only where \
                     none lies"
                ));
            }
            counted = counted.saturating_add(1);
            weight = weight.saturating_add(bytes.len() as u64);
            if counted > MOST_FILES || weight > MOST_BYTES {
                return Err(format!(
                    "the recorded files and the starting files pass {MOST_FILES} files or \
                     {MOST_BYTES} bytes"
                ));
            }
            read_in.push((path.clone(), bytes));
        }
        self.laid(&read_in)
    }

    /// Each of `files` written at its path beneath the copy as it is, in place of any file
    /// there, every directory open to whoever the run is.
    pub(crate) fn laid(&self, files: &[(String, Vec<u8>)]) -> Result<(), String> {
        files.iter().try_for_each(|(path, bytes)| {
            let at = self.copy.join(path);
            if std::fs::symlink_metadata(&at).is_ok_and(|kind| !kind.is_file()) {
                return Err(format!(
                    "{path} is not a file among the starting files, so nothing is laid over it"
                ));
            }
            std::fs::remove_file(&at)
                .or_else(|why| {
                    if why.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(why)
                    }
                })
                .and_then(|()| self.placed(path, bytes))
                .map_err(|why| unmade(&at, &why))
        })
    }

    /// Every file written beneath the copy, every directory open to whoever the run is.
    fn filled(&self, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
        std::fs::create_dir(&self.copy)
            .and_then(|()| fs::set_mode_at(&self.copy, fs::SHARED_DIRECTORY))
            .and_then(|()| {
                files
                    .iter()
                    .try_for_each(|(path, bytes)| self.placed(path, bytes))
            })
    }

    /// One file written at `path` beneath the copy, with each directory on the way to it
    /// that is not there yet, all of them open to whoever the run is.
    fn placed(&self, path: &str, bytes: &[u8]) -> std::io::Result<()> {
        let at = self.copy.join(path);
        let mut parent = at.parent();
        let mut made = Vec::new();
        while let Some(dir) = parent.filter(|dir| *dir != self.copy && !dir.exists()) {
            made.push(dir.to_path_buf());
            parent = dir.parent();
        }
        made.iter()
            .rev()
            .try_for_each(|dir| {
                std::fs::create_dir(dir).and_then(|()| fs::set_mode_at(dir, fs::SHARED_DIRECTORY))
            })
            .and_then(|()| std::fs::write(&at, bytes))
            .and_then(|()| fs::set_mode_at(&at, 0o666))
    }
}

/// Remove every copy beneath `temp` that a run before this one left there.
pub(super) fn swept(temp: &Path, now: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    for at in entries.flatten().map(|entry| entry.path()) {
        let ours = at
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(NAMED));
        let old = std::fs::symlink_metadata(&at)
            .ok()
            .filter(std::fs::Metadata::is_dir)
            .and_then(|kind| kind.modified().ok())
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > crate::ports::program::LEFT_BEHIND);
        if ours && old {
            let _ = std::fs::remove_dir_all(&at);
        }
    }
}

impl Drop for Throwaway {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Why a copy could not be made.
fn unmade(at: &Path, why: &std::io::Error) -> String {
    format!(
        "the throwaway copy of the starting files could not be made at {}: {why}",
        at.display()
    )
}

/// `at` given `mode`, or why it could not be, as a copy that could not be made says it.
fn reopened(at: &Path, mode: u32) -> Result<(), String> {
    fs::set_mode_at(at, mode).map_err(|why| unmade(at, &why))
}

/// Every file of a service's starting files, with its path beneath their directory,
/// sorted; none where the directory is not there, and refused where a link stands
/// anywhere from the source down, where anything is neither a file nor a directory, or
/// where they pass the bounds.
pub(crate) fn held(starting: Option<Starting<'_>>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let Some(starting) = starting else {
        return Ok(Vec::new());
    };
    tree(
        starting.root,
        &starting.at(),
        (MOST_FILES, MOST_BYTES),
        &format!("service {}'s starting files", starting.service),
    )
}

/// Every file at `starting`, each file `replaced` names by its path among them holding the
/// bytes of the file beneath the plugin's source it names; refused where no starting file
/// lies at a path, where a file is refused as [`sourced`] refuses it, or where they then
/// pass the bytes the starting files may weigh.
fn replacing(
    starting: Starting<'_>,
    replaced: &BTreeMap<String, String>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = held(Some(starting))?;
    for (path, file) in replaced {
        let at = shipped_at(&files, path)?;
        let bytes = sourced(starting.root, file, path, MOST_BYTES)?;
        let (named, _) = files.swap_remove(at);
        files.push((named, bytes));
    }
    let weight: u64 = files.iter().map(|(_, bytes)| bytes.len() as u64).sum();
    if weight > MOST_BYTES {
        return Err(format!(
            "service {}'s starting files pass {MOST_BYTES} bytes with those a recording \
             replaces",
            starting.service
        ));
    }
    Ok(files)
}

/// Which of the starting `files` lies at `path`, or the refusal of a recording that replaces
/// one where none does.
pub(crate) fn shipped_at(files: &[(String, Vec<u8>)], path: &str) -> Result<usize, String> {
    files
        .iter()
        .position(|(at, _)| Path::new(at) == Path::new(path))
        .ok_or_else(|| {
            format!("{path} is replaced for a recording, and no starting file lies there")
        })
}

#[cfg(test)]
mod tests;
