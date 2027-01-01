//! The directories a removal leaves because something is in them, told apart: one holding
//! only what the plugin's own service wrote, one holding another part's files, and one
//! holding something nobody here accounts for, which stays a change that did not go back.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::app::putting_back::{Left, Noted, Reversal, STILL_HOLDING};
use crate::plugin::{Installed, configuration, mount_tree};

/// Whose files may lie where a plugin was removed.
pub(super) struct Accounts<'a> {
    /// The plugin removed.
    pub(super) gone: &'a Installed,
    /// The directory of the project.
    pub(super) stack: &'a Path,
    /// Every path the journal says the plugin made.
    pub(super) made: &'a BTreeSet<String>,
    /// Every path of another part's own, with whose it is.
    pub(super) others: Vec<(String, PathBuf)>,
}

/// Whose files a directory holds.
#[derive(Default)]
struct Held {
    /// Each directory of the removed plugin's own services.
    own: BTreeSet<(PathBuf, String)>,
    /// Every other part with a file or directory in it.
    others: BTreeSet<String>,
}

/// The directories of `service` beneath `stack` that are its own.
pub(super) fn trees(stack: &Path, service: &str) -> [PathBuf; 2] {
    [configuration(stack, service), mount_tree(stack, service)]
}

impl Accounts<'_> {
    /// `back` with each directory left for what is in it noted, with whose that is, where
    /// everything in it is accounted for, and the rest left as they are.
    pub(super) fn settled(&self, back: &mut Reversal) {
        let mut own: BTreeSet<(PathBuf, String)> = BTreeSet::new();
        let mut kept: Vec<Left> = Vec::new();
        for one in std::mem::take(&mut back.left) {
            let held = (one.because == STILL_HOLDING)
                .then(|| self.held(Path::new(&one.target)))
                .flatten();
            let Some(held) = held else {
                kept.push(one);
                continue;
            };
            own.extend(held.own);
            if !held.others.is_empty() {
                back.noted.push(shared(one.target, &held.others));
            }
        }
        back.left = kept;
        back.noted.extend(
            own.iter()
                .filter(|(path, _)| {
                    !own.iter()
                        .any(|(other, _)| other != path && path.starts_with(other))
                })
                .map(|(path, service)| written(path, service)),
        );
    }

    /// Whose files `at` holds, or nothing where that cannot be told in full or something
    /// the plugin's installs made is still in it.
    fn held(&self, at: &Path) -> Option<Held> {
        if self.unreturned(at) {
            return None;
        }
        let mut held = Held::default();
        let told = match self.service(at) {
            Some(service) => {
                self.own(at, service, &mut held);
                true
            }
            None => self.walked(at, &mut held),
        };
        (told && !(held.own.is_empty() && held.others.is_empty())).then_some(held)
    }

    /// Put `at`, which lies in a directory of `service`, in `held`: as another part's where
    /// one keeps its files there too, and as the service's own otherwise.
    fn own(&self, at: &Path, service: &str, held: &mut Held) {
        let sharing: Vec<String> = self
            .others
            .iter()
            .filter(|(_, path)| {
                at.starts_with(path) || (path.starts_with(at) && path.symlink_metadata().is_ok())
            })
            .map(|(name, _)| name.clone())
            .collect();
        if sharing.is_empty() {
            held.own.insert((at.to_path_buf(), service.to_owned()));
        }
        held.others.extend(sharing);
    }

    /// Put whose everything in `at` is in `held`: false where a file is nobody's here or a
    /// directory could not be read. No link is followed.
    fn walked(&self, at: &Path, held: &mut Held) -> bool {
        let Some(entries) = std::fs::read_dir(at).ok().and_then(whole) else {
            return false;
        };
        for entry in entries {
            let path = entry.path();
            if let Some(service) = self.service(&path) {
                self.own(&path, service, held);
            } else if let Some(name) = self.other(&path) {
                held.others.insert(name.to_owned());
            } else if !directory(&path) || !self.walked(&path, held) {
                return false;
            }
        }
        true
    }

    /// Whether a file the plugin's installs made is still in `at`, or whether one is could
    /// not be told.
    fn unreturned(&self, at: &Path) -> bool {
        self.made
            .iter()
            .map(Path::new)
            .filter(|path| path.starts_with(at) && *path != at)
            .any(|path| match path.symlink_metadata() {
                Ok(found) => !found.is_dir(),
                Err(why) => !matches!(why.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
            })
    }

    /// The removed plugin's service whose directory `path` is or lies in.
    fn service(&self, path: &Path) -> Option<&str> {
        self.gone
            .services
            .iter()
            .map(|placed| placed.service.as_str())
            .find(|service| {
                trees(self.stack, service)
                    .iter()
                    .any(|root| path.starts_with(root))
            })
    }

    /// The other part `path` is, or lies in a directory, of.
    fn other(&self, path: &Path) -> Option<&str> {
        self.others
            .iter()
            .find(|(_, theirs)| path.starts_with(theirs))
            .map(|(name, _)| name.as_str())
    }
}

/// Every entry of `listing`, or nothing where it broke off before its end.
pub(super) fn whole<Entry>(
    listing: impl Iterator<Item = std::io::Result<Entry>>,
) -> Option<Vec<Entry>> {
    listing.collect::<std::io::Result<_>>().ok()
}

/// Whether `path` itself, no link followed, is a directory.
fn directory(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|found| found.is_dir())
}

/// What is said of `target`, left because files of `others` are in it.
fn shared(target: String, others: &BTreeSet<String>) -> Noted {
    let names: Vec<&str> = others.iter().map(String::as_str).collect();
    Noted {
        target,
        because: format!("files of {} are in it, so it is left", names.join(", ")).into(),
    }
}

/// What is said of `path`, left with what `service` wrote into it.
fn written(path: &Path, service: &str) -> Noted {
    Noted {
        target: path.display().to_string(),
        because: format!(
            "it holds what {service} wrote there itself, so it is left; delete it if you do \
             not want to keep what is in it"
        )
        .into(),
    }
}
