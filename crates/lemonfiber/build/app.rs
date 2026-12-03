//! Whether the app a build would embed is exactly the commit the core pins for it.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The object type of a file in a tree, as `ls-tree` names it.
const FILE: &str = "blob";

/// The modes `ls-tree` gives a file that is not a link.
const PLAIN: [&str; 2] = ["100644", "100755"];

/// The mode of a commit a tree pins, another repository's, as `ls-files` names it.
const PINNED: &str = "160000";

/// Where a repository keeps which commit its checkout has, as `git rev-parse
/// --git-path` names them: `HEAD`, and the refs it may name, loose, packed or in a
/// reftable.
const CHECKED_OUT_FROM: [&str; 4] = ["HEAD", "refs", "packed-refs", "reftable"];

/// Where a repository keeps its index, as `git rev-parse --git-path` names it.
const PINNED_IN: &str = "index";

/// How many paths one `git hash-object` is given, so no command line outgrows what a
/// platform starts.
const HASHED_AT_ONCE: usize = 64;

/// What reading the app against its pinned commit found, where the build may go on.
#[derive(Debug, PartialEq, Eq)]
pub enum Checked {
    /// The directory holds no file the build would embed: this build carries no app.
    Empty,
    /// Every file the build would embed is the pinned commit's, byte for byte, and the
    /// commit holds no other.
    AsCommitted,
}

/// Why the app a build would embed cannot be shown to be its pinned commit.
#[derive(Debug, PartialEq, Eq)]
pub enum Unchecked {
    /// The app's directory cannot be read.
    Unread(String),
    /// `git` cannot be run, so nothing can be compared.
    NoGit(String),
    /// The app's directory is not the top of a checkout of its own, so it has no commit.
    NoCheckout(String),
    /// The core is not a checkout, or pins no commit for the app, so which commit the app
    /// must be is unknown.
    NoPin(String),
    /// `git` was run and could not answer a question the comparison asks.
    Unanswered(String),
    /// The commit checked out in the app's directory is not the one the core pins.
    NotPinned {
        /// The commit the core pins.
        pinned: String,
        /// The commit checked out in the app's directory.
        checked_out: String,
    },
    /// Files the build would embed that are not the commit's, and the commit's files the
    /// build would not embed.
    Differs(Vec<String>),
}

/// The app at `app` beneath the core's checkout at `core`, held to the commit the core
/// pins for it, file by file as the build embeds it: every plain file beneath it but
/// those with a name `left_out` says the tree keeps for itself on the way.
///
/// # Errors
///
/// [`Unchecked`] where the directory holds a file the build would embed and the files
/// cannot be shown to be exactly the pinned commit's.
pub fn as_committed(
    core: &Path,
    app: &Path,
    left_out: fn(&OsStr) -> bool,
) -> Result<Checked, Unchecked> {
    let dir = core.join(app);
    let held = lemonfiber_platform::fs::plain_files(&dir, left_out)
        .map_err(|error| Unchecked::Unread(format!("{}: {error}", dir.display())))?;
    if held.is_empty() {
        return Ok(Checked::Empty);
    }
    let git = Git::new()?;
    if !git.top(&dir) {
        return Err(Unchecked::NoCheckout(format!(
            "{} is not the top of a checkout of its own",
            dir.display()
        )));
    }
    let pinned = git.pin(core, app)?;
    let checked_out = git.answer(&dir, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    let checked_out = checked_out.trim().to_owned();
    if checked_out != pinned {
        return Err(Unchecked::NotPinned {
            pinned,
            checked_out,
        });
    }
    let differs = differences(&git, &dir, &held, left_out)?;
    if differs.is_empty() {
        Ok(Checked::AsCommitted)
    } else {
        Err(Unchecked::Differs(differs))
    }
}

/// The files and directories whose change can change what [`as_committed`] finds while
/// no file of the app changes: where the app's checkout keeps the commit it has checked
/// out, in every form git stores a ref in, and the core's index, which holds the pin.
/// Those git cannot name, and those not there, are left out.
#[must_use]
pub fn watched(core: &Path, app: &Path) -> Vec<PathBuf> {
    let dir = core.join(app);
    Git::new()
        .map(|git| {
            let checked_out: &[&str] = if git.top(&dir) {
                &CHECKED_OUT_FROM
            } else {
                &[]
            };
            checked_out
                .iter()
                .map(|name| (dir.as_path(), *name))
                .chain([(core, PINNED_IN)])
                .filter_map(|(dir, name)| {
                    let at = ["rev-parse", "--path-format=absolute", "--git-path", name];
                    git.answer(dir, &at).ok()
                })
                .map(|path| PathBuf::from(path.trim()))
                .filter(|path| path.exists())
                .collect()
        })
        .unwrap_or_default()
}

/// What differs between the files the build would embed from `dir` and the files of the
/// commit checked out there that it would embed.
fn differences(
    git: &Git,
    dir: &Path,
    held: &[PathBuf],
    left_out: fn(&OsStr) -> bool,
) -> Result<Vec<String>, Unchecked> {
    let listing = git.answer(dir, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"])?;
    let committed: BTreeMap<String, Entry> = listing
        .split('\0')
        .filter_map(Entry::read)
        .filter(|(path, _)| !path.split('/').any(|name| left_out(OsStr::new(name))))
        .collect();
    let asked: BTreeSet<String> = held.iter().map(|path| slashed(path)).collect();
    let asked: Vec<&String> = asked.iter().collect();
    let mut hashed = Vec::new();
    for some in asked.chunks(HASHED_AT_ONCE) {
        let mut args = vec!["hash-object", "--no-filters", "--"];
        args.extend(some.iter().map(|path| path.as_str()));
        let objects = git.answer(dir, &args)?;
        hashed.extend(objects.lines().map(str::to_owned));
    }
    let mut differs = Vec::new();
    for (index, path) in asked.iter().enumerate() {
        let object = hashed.get(index).map(String::as_str).unwrap_or_default();
        match committed.get(*path) {
            Some(entry) if !entry.plain() => {
                differs.push(format!("{path} is not a plain file in the commit"));
            }
            Some(entry) if entry.object == object => {}
            Some(_) => differs.push(format!("{path} is not the commit's")),
            None => differs.push(format!("{path} is not in the commit")),
        }
    }
    differs.extend(
        committed
            .keys()
            .filter(|path| !asked.contains(path))
            .map(|path| format!("{path} is in the commit and would not be embedded")),
    );
    Ok(differs)
}

/// `path`'s names joined with `/`, as git names a path in a tree.
fn slashed(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// One path of a tree, as `ls-tree` lists it.
struct Entry {
    mode: String,
    kind: String,
    object: String,
}

impl Entry {
    /// The path and entry of one `<mode> <type> <object>\t<path>` record.
    fn read(record: &str) -> Option<(String, Self)> {
        let (meta, path) = record.split_once('\t')?;
        let mut parts = meta.split(' ');
        let entry = Self {
            mode: parts.next()?.to_owned(),
            kind: parts.next()?.to_owned(),
            object: parts.next()?.to_owned(),
        };
        Some((path.to_owned(), entry))
    }

    /// Whether it is a file and not a link or another checkout.
    fn plain(&self) -> bool {
        self.kind == FILE && PLAIN.contains(&self.mode.as_str())
    }
}

/// `git`, run without the variables that point it at a repository other than the one
/// its directory is in.
struct Git {
    redirecting: Vec<String>,
}

impl Git {
    /// The variables git itself names as redirecting it, read from git.
    fn new() -> Result<Self, Unchecked> {
        let asking = Self {
            redirecting: Vec::new(),
        };
        let named = asking.answer(Path::new("."), &["rev-parse", "--local-env-vars"])?;
        Ok(Self {
            redirecting: named.lines().map(str::to_owned).collect(),
        })
    }

    /// Whether `dir` is the top of the checkout it is in.
    fn top(&self, dir: &Path) -> bool {
        let own = std::fs::canonicalize(dir).ok();
        let top = self.answer(dir, &["rev-parse", "--show-toplevel"]).ok();
        top.and_then(|top| std::fs::canonicalize(top.trim()).ok())
            .is_some_and(|found| Some(found) == own)
    }

    /// The commit the core's index pins at `app`.
    fn pin(&self, core: &Path, app: &Path) -> Result<String, Unchecked> {
        if !self.top(core) {
            return Err(Unchecked::NoPin(format!(
                "{} is not the top of a checkout",
                core.display()
            )));
        }
        let named = slashed(app);
        let staged = self.answer(core, &["ls-files", "--stage", "-z", "--", &named])?;
        let pinned = staged.split('\0').find_map(|record| {
            let (meta, path) = record.split_once('\t')?;
            let mut parts = meta.split(' ');
            let (mode, object) = (parts.next()?, parts.next()?);
            (path == named && mode == PINNED).then(|| object.to_owned())
        });
        pinned.ok_or_else(|| {
            Unchecked::NoPin(format!(
                "the checkout at {} pins no commit at {named}",
                core.display()
            ))
        })
    }

    /// What `git -C dir <args>` prints.
    fn answer(&self, dir: &Path, args: &[&str]) -> Result<String, Unchecked> {
        let mut command = Command::new("git");
        command.arg("-C").arg(dir).args(args).stdin(Stdio::null());
        for name in &self.redirecting {
            command.env_remove(name);
        }
        let done = command
            .output()
            .map_err(|error| Unchecked::NoGit(error.to_string()))?;
        if !done.status.success() {
            return Err(Unchecked::Unanswered(format!(
                "`git {}` in {}: {}",
                args.join(" "),
                dir.display(),
                String::from_utf8_lossy(&done.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    }
}
