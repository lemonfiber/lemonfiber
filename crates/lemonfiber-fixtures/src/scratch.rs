//! A directory of one test's own, removed when the test is done with it.
//!
//! A test holds a [`Scratch`], or hands it to the context it builds, and the directory
//! goes when the last holder is done with it. What a test asks for sits in a directory of
//! that test's own, inside one of its process's own, and the first ask in each process
//! sweeps every other process's directory that has gone `STALE`.

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, SystemTime};

/// What the name of every process's scratch directory starts with, and all the sweep
/// ever removes.
const PREFIX: &str = "lemonfiber-test-";

/// How long a process's scratch directory goes untouched before the sweep takes it:
/// longer than one test process runs.
const STALE: Duration = Duration::from_secs(30 * 60);

/// A directory unique to one test, removed with everything in it when dropped.
///
/// Named for the file that asked and the name it gave, inside the directory of the test
/// that asked, known by its thread: the harness runs each test on one of its own, and a
/// process gives no two threads one id. A test asking for one name twice from one file is
/// given one directory, which is how it finds again what a fixture it called wrote. Two
/// tests are given two whatever they call theirs, and what one makes beside its directory
/// is its own as well, so tests running side by side in one process never read each
/// other's files. A thread a test starts is given directories apart from the test's.
///
/// It stands for a path inside that directory where a test is about one file in it,
/// and the whole directory still goes when it is dropped.
#[derive(Debug)]
pub struct Scratch {
    root: PathBuf,
    at: PathBuf,
}

impl Scratch {
    /// A new, empty directory for the test `name`.
    #[must_use]
    #[track_caller]
    pub fn new(name: &str) -> Self {
        let scratch = Self::unmade(name);
        let _ = std::fs::create_dir_all(&scratch.root);
        scratch
    }

    /// A path of the test `name`'s own that nothing exists at yet, for the tests about
    /// what creates it.
    #[must_use]
    #[track_caller]
    pub fn unmade(name: &str) -> Self {
        let scratch = Self::named(name);
        let _ = std::fs::remove_dir_all(&scratch.root);
        scratch
    }

    /// The test `name`'s directory as it stands, emptied of nothing: for a test
    /// finding again what a fixture it called has already written there.
    #[must_use]
    #[track_caller]
    pub fn named(name: &str) -> Self {
        static SWEPT: Once = Once::new();
        SWEPT.call_once(|| sweep(&std::env::temp_dir(), SystemTime::now(), &process()));
        let asking: String = std::panic::Location::caller()
            .file()
            .chars()
            .map(|letter| {
                if letter.is_ascii_alphanumeric() {
                    letter
                } else {
                    '-'
                }
            })
            .collect();
        let own = own();
        let _ = std::fs::create_dir_all(&own);
        let path = own.join(format!("{asking}-{name}"));
        Self {
            at: path.clone(),
            root: path,
        }
    }

    /// The directory of the test running now, named for its thread, which the harness names
    /// for the test.
    #[must_use]
    #[track_caller]
    pub fn of_this_test() -> Self {
        let thread = std::thread::current();
        Self::named(&thread.name().unwrap_or_default().replace("::", "-"))
    }

    /// The same directory, standing for `relative` inside it.
    #[must_use]
    pub fn within(mut self, relative: &str) -> Self {
        let root = std::mem::take(&mut self.root);
        Self {
            at: root.join(relative),
            root,
        }
    }

    /// The path it stands for.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.at
    }

    /// The path it stands for as a `&'static Path`, for what holds one, such as a stack
    /// source. The directory still goes when this is dropped.
    #[must_use]
    pub fn leaked(&self) -> &'static Path {
        Box::leak(self.at.clone().into_boxed_path())
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.at
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.at
    }
}

/// The directory every scratch directory asked for on this thread sits in.
fn own() -> PathBuf {
    let thread = format!("{:?}", std::thread::current().id());
    process().join(thread.replace(|letter: char| !letter.is_ascii_digit(), ""))
}

/// The directory every scratch directory of this process sits in.
fn process() -> PathBuf {
    std::env::temp_dir().join(format!("{PREFIX}{}", std::process::id()))
}

/// Remove every scratch directory under `root` but `own` that was last touched longer
/// ago than [`STALE`] before `now`.
fn sweep(root: &Path, now: SystemTime, own: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(PREFIX) && entry.path() != own;
        let stale = entry
            .metadata()
            .and_then(|about| about.modified())
            .is_ok_and(|touched| now.duration_since(touched).is_ok_and(|age| age > STALE));
        if ours && stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The directory `service` mounts from beneath the project at `project` made a link to a
/// directory beside the project, as a container that planted one would leave it, where
/// the platform makes links.
pub fn linked_away(project: &Path, service: &str) {
    let outside = project.with_file_name("outside");
    let at = project.join("config").join(service);
    let _ = std::fs::create_dir_all(&outside);
    let _ = std::fs::create_dir_all(project.join("config"));
    let _ = std::fs::remove_dir_all(&at);
    let _ = lemonfiber_platform::fs::link_directory(&outside, &at);
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !self.root.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

#[cfg(test)]
mod tests;
