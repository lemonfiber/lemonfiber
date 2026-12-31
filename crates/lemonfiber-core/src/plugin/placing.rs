//! Where an install puts what it writes, and what each of those writes is.
//!
//! The install record settles *what* was decided; this settles *where that lands on
//! the machine*. Kept apart from both the record and the container for the reason
//! the container is kept apart from the record: a copy of a derivation is free to
//! disagree with the derivation, so there is one place that turns an installed
//! plugin into a list of paths and one place that turns it into a container.
//!
//! **Almost every write is a path lemonfiber creates, and that is what makes the
//! reversal ordinary.** A file the install makes is journalled as
//! [`crate::journal::Kind::Made`], which the rollback layer already classifies as
//! reversible in full and already undoes by removing exactly the path that was made.
//!
//! **The project is the one file every plugin shares.** Its entries are written into the
//! project lemonfiber generates for the whole stack, so an install writes the project
//! over and journals what it held before ([`crate::journal::Kind::Rewritten`]), or makes
//! it where there was none.
//!
//! Nothing here touches a disk. It is given a record and a stack directory and
//! answers with a list, so every arrangement can be put in front of a test without
//! one.

use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::{is_target, PICTURES};

use super::container::Reading;
use super::installed::{Installed, Placed};
use crate::project::entry::{service_config_dir, MOUNT_TREE};

/// One thing an install puts on the machine.
///
/// A path and what lands at it. The two are one type rather than two because the
/// caller does the same thing with every one — journals it, then makes it — and a
/// caller holding two lists is a caller free to journal one and write the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    /// Where it goes.
    pub path: PathBuf,
    /// What lands there.
    pub lands: Lands,
}

/// What one write puts at its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lands {
    /// A directory brought into being beneath the stack directory, reached through no
    /// link on the way.
    Directory {
        /// The stack directory it lies beneath.
        beneath: PathBuf,
    },
    /// The generated project, written whole with the plugin's entries in it.
    Document {
        /// What the project held before, where there was one.
        previous: Option<String>,
        /// What it is to hold.
        text: String,
    },
    /// The key lemonfiber asks the plugin's adapter with, minted as it is written.
    Key,
    /// A service's own secrets file, each variable's value read as it is written.
    Secrets(Vec<super::container::Variable>),
    /// A file the plugin's source ships for one of its services, as shipped, each secret
    /// it names written in where it is `seeded`.
    Starting {
        /// What the source ships.
        bytes: Vec<u8>,
        /// Whether it names a secret, and so is written with its value.
        seeded: bool,
    },
    /// The credentials an adapter reads its upstream's with.
    Upstream {
        /// Each field, to the id of the plugin's secret it holds.
        fields: std::collections::BTreeMap<String, String>,
        /// The id of each secret among them left out while nothing holds it: a code that
        /// lapses, and a value a recipe captures.
        awaited: std::collections::BTreeSet<String>,
    },
}

impl Write {
    /// A directory the install makes beneath the stack directory `stack`.
    fn directory(path: PathBuf, stack: &Path) -> Self {
        Self {
            path,
            lands: Lands::Directory {
                beneath: stack.to_path_buf(),
            },
        }
    }

    /// The generated project at `path`, holding `previous` now and `text` once written.
    #[must_use]
    pub const fn project(path: PathBuf, previous: Option<String>, text: String) -> Self {
        Self {
            path,
            lands: Lands::Document { previous, text },
        }
    }

    /// The key file an adapter service is asked under.
    const fn key(path: PathBuf) -> Self {
        Self {
            path,
            lands: Lands::Key,
        }
    }

    /// Whether this write is a directory rather than a file.
    #[must_use]
    pub const fn is_directory(&self) -> bool {
        matches!(self.lands, Lands::Directory { .. })
    }
}

/// Where the key lemonfiber asks a plugin's adapter service with is kept: in that
/// service's own configuration directory, where its container reads it.
#[must_use]
pub fn key_file(stack: &Path, service: &str) -> PathBuf {
    configuration(stack, service).join(lemonfiber_contract::adapter::KEY_FILE)
}

/// Where one of a plugin's services keeps the sources of its further mounts.
#[must_use]
pub fn mount_tree(stack: &Path, service: &str) -> PathBuf {
    stack.join(MOUNT_TREE).join(service)
}

/// Where the pictures the page of one of a plugin's services shows are kept, in that
/// service's mount tree, where it says they are served from somewhere the model allows.
#[must_use]
pub fn pictures(stack: &Path, placed: &Placed) -> Option<PathBuf> {
    placed
        .fields
        .pictures
        .as_deref()
        .filter(|to| is_target(to, placed.takes_data))
        .map(|_| mount_tree(stack, &placed.service).join(PICTURES))
}

/// Every further mount source of an installed plugin's services the model allows, and where
/// the pictures of each are kept, each inside its service's mount tree.
#[must_use]
pub fn mount_sources(installed: &Installed, stack: &Path) -> Vec<PathBuf> {
    installed
        .services
        .iter()
        .flat_map(|placed| {
            let tree = mount_tree(stack, &placed.service);
            super::container::mounts(placed)
                .map(move |mount| tree.join(&mount.from))
                .chain(pictures(stack, placed))
        })
        .collect()
}

/// Where the accounts that decide who holds one of a plugin's services are kept, where its
/// manifest names other services of the plugin that keep them or it is claimed with a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accounts {
    /// The plugin that brought the services.
    pub plugin: String,
    /// The service they decide about.
    pub service: String,
    /// The mount tree of each service that keeps them, or its own configuration directory
    /// where no other does.
    pub trees: Vec<PathBuf>,
    /// The setting of each code the service is claimed with; empty where it takes none.
    pub codes: Vec<String>,
}

impl Accounts {
    /// Where the accounts of `placed`, a service of `installed`, are kept beneath `stack`, or
    /// nothing where it names no service of `installed` that keeps them and takes no code.
    #[must_use]
    pub fn of(installed: &Installed, placed: &Placed, stack: &Path) -> Option<Self> {
        let codes: Vec<String> = installed
            .codes(placed)
            .iter()
            .map(|code| crate::settings::named(&installed.plugin, code))
            .collect();
        let mut trees: Vec<PathBuf> = installed
            .services
            .iter()
            .filter(|one| placed.fields.accounts_in.contains(&one.service))
            .map(|one| mount_tree(stack, &one.service))
            .collect();
        if trees.is_empty() && !codes.is_empty() {
            trees.push(configuration(stack, &placed.service));
        }
        (!trees.is_empty()).then(|| Self {
            plugin: installed.plugin.clone(),
            service: placed.service.clone(),
            trees,
            codes,
        })
    }

    /// How the operator frees a service called `name` that is claimed with a code, and claims it
    /// anew; nothing where it takes none.
    #[must_use]
    pub fn recoded(&self, name: &str) -> Option<String> {
        let entering: Vec<String> = self
            .codes
            .iter()
            .map(|code| format!("lemonfiber settings secret {code}"))
            .collect();
        (!entering.is_empty()).then(|| {
            format!(
                "you can leave {name} out with lemonfiber plugin remove {}. To claim it anew, stop \
                 it with lemonfiber down --service {} where it runs, empty {}, which deletes its \
                 settings and all else it keeps there, run lemonfiber up, then enter a new code \
                 with {}",
                self.plugin,
                self.service,
                self.listed(),
                entering.join(" and ")
            )
        })
    }

    /// Each mount tree by its path, in one line.
    #[must_use]
    pub fn listed(&self) -> String {
        self.trees
            .iter()
            .map(|tree| tree.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Where one of a plugin's services keeps its own configuration.
#[must_use]
pub fn configuration(stack: &Path, service: &str) -> PathBuf {
    service_config_dir(stack, service)
}

/// Everything installing this plugin writes, in the order it is written.
///
/// Ordered, and the order is load-bearing twice over. The configuration directories
/// come first because the project mounts them, so a stop between the two leaves
/// directories nothing references rather than an entry mounting a directory that is not
/// there. And within the directories a parent comes before its child, so a reversal
/// walking the record backwards removes the child first.
///
/// `project`, where the project changes, comes after them for the same reason the applied
/// marker is last in an apply: it is the write that makes the rest take effect, so a run
/// that stopped short of it has changed nothing Compose will read.
#[must_use]
pub fn writes(
    installed: &Installed,
    stack: &Path,
    reading: &Reading<'_>,
    starting: Vec<Write>,
    project: Option<Write>,
) -> Vec<Write> {
    let mut planned: Vec<Write> = installed
        .services
        .iter()
        .map(|placed| Write::directory(configuration(stack, &placed.service), stack))
        .collect();
    for placed in &installed.services {
        let mut writable = super::container::mounts(placed).peekable();
        let pictures = pictures(stack, placed);
        if writable.peek().is_none() && pictures.is_none() {
            continue;
        }
        let tree = mount_tree(stack, &placed.service);
        planned.push(Write::directory(tree.clone(), stack));
        planned.extend(
            writable
                .filter(|mount| !mount.ro)
                .map(|mount| Write::directory(tree.join(&mount.from), stack))
                .chain(pictures.map(|at| Write::directory(at, stack))),
        );
    }
    planned.extend(
        installed
            .services
            .iter()
            .filter(|placed| !placed.speaks.is_empty())
            .map(|placed| Write::key(key_file(stack, &placed.service))),
    );
    planned.extend(starting);
    planned.extend(
        installed
            .services
            .iter()
            .filter(|placed| !placed.upstream.is_empty())
            .map(|placed| Write {
                path: configuration(stack, &placed.service)
                    .join(lemonfiber_contract::adapter::UPSTREAM_FILE),
                lands: Lands::Upstream {
                    fields: placed.upstream.clone(),
                    awaited: installed.declared.awaited(),
                },
            }),
    );
    planned.extend(installed.services.iter().filter_map(|placed| {
        super::container::secrets_file(placed, reading).map(|path| Write {
            path,
            lands: Lands::Secrets(super::container::variables(installed, placed, reading)),
        })
    }));
    planned.extend(project);
    planned
}

#[cfg(test)]
mod tests;
