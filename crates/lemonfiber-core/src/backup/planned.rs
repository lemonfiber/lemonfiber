//! What a capture copies and by which parts it is judged, and where a restore writes the
//! same things back, decided from the layout and the scope alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::{rebuilt, Grounds, Item, Scope};

/// What says that something has run, and so keeps files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// The engine holds a container of it.
    Contained {
        /// The engine's name for the container.
        id: String,
        /// Whether the stack's last start ran it too.
        recorded: bool,
    },
    /// The stack's last start ran it, and the engine holds no container of it.
    Recorded,
    /// A container of a setup being taken over mounts it.
    Theirs,
}

/// One part a capture is judged by: a service's own configuration, or a tree of a setup
/// being taken over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Where it is looked for, and what it is called.
    pub item: Item,
    /// The service it is of, where it is one of the stack's.
    pub service: Option<String>,
    /// What says it has run, so it has to be where it is looked for, where anything does.
    pub ran: Option<Ran>,
}

/// What a capture will copy, decided from the layout and the scope alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The scope this plan covers.
    pub scope: Scope,
    /// Each thing to copy, in a stable order.
    pub items: Vec<Item>,
    /// Whether the captured set carries credentials, and so is sensitive.
    pub sensitive: bool,
    /// Each part of it that is judged by itself.
    pub parts: Vec<Part>,
    /// Whether nothing could say what has run, so finding no file at all proves nothing.
    pub unproven: bool,
}

/// Where inside the archive each captured area lands.
///
/// Constants rather than inline strings so the writer and the reader cannot drift
/// onto different names for the same area.
pub(super) mod area {
    /// lemonfiber's own configuration — `.env`, the change journal, setup progress.
    pub const CONFIG: &str = "config";
    /// The per-service configuration directories the containers mount.
    pub const SERVICES: &str = "services";
    /// The materialised stack: the project and every service's starting files.
    pub const STACK: &str = "stack";
    /// The trees of a setup lemonfiber does not manage, captured before a takeover.
    ///
    /// Absent from [`super::destinations`] on purpose: there is no place on this
    /// machine lemonfiber may write these back to, so the area a restore would need
    /// to aim at simply does not exist.
    pub(crate) const EXISTING: &str = "existing";
}

/// Decide what a capture of `scope` copies, from the install layout.
///
/// Whole-stack takes lemonfiber's configuration (which defines the expected
/// state), every service's configuration and database, and the materialised
/// stack beside them. A single service takes only its own configuration directory. Neither
/// takes the media library, downloads or images — those live outside this layout
/// entirely, so excluding them is structural rather than a filter that could be
/// forgotten — and neither takes what [`REBUILT`](super::REBUILT) names inside it.
///
/// The set is marked sensitive when it carries credentials: lemonfiber's `.env`
/// holds the VPN key and provider passwords, and each service's configuration
/// holds its API key, so any capture of either is exactly as sensitive as the
/// secrets inside it.
#[must_use]
pub fn plan(grounds: &Grounds, scope: &Scope, declared: &[(String, String)]) -> Plan {
    let items = match scope {
        Scope::WholeStack => {
            let linked = grounds.linked();
            let mut left_out = rebuilt(None, declared);
            left_out.extend(linked.iter().map(PathBuf::from));
            [
                Item {
                    source: grounds.configuration().to_path_buf(),
                    archive_path: area::CONFIG.to_owned(),
                    label: "lemonfiber configuration".to_owned(),
                    left_out: grounds.beside_configuration(),
                },
                Item {
                    source: grounds.services(),
                    archive_path: area::SERVICES.to_owned(),
                    label: "service configuration".to_owned(),
                    left_out,
                },
            ]
            .into_iter()
            .chain(
                linked
                    .iter()
                    .map(|name| of_service(grounds, name, declared)),
            )
            .chain(grounds.stack())
            .collect()
        }
        Scope::Service { name } => vec![of_service(grounds, name, declared)],
        // The only scope that reads nothing from `grounds`: an existing setup keeps
        // its configuration where it keeps it, and the survey is what found out
        // where that is.
        Scope::Existing { trees, .. } => trees
            .iter()
            .map(|tree| Item {
                source: PathBuf::from(&tree.host_path),
                archive_path: tree.archive_path.clone(),
                label: tree.host_path.clone(),
                left_out: Vec::new(),
            })
            .collect(),
    };

    // Every scope captures credential-bearing configuration — the `.env`'s VPN key
    // and provider passwords, a service's own API key — so a capture is always as
    // sensitive as those secrets, and is marked so rather than inferred loosely.
    let parts = match scope {
        Scope::Existing { .. } => items
            .iter()
            .map(|item| Part {
                item: item.clone(),
                service: None,
                ran: Some(Ran::Theirs),
            })
            .collect(),
        Scope::WholeStack | Scope::Service { .. } => Vec::new(),
    };
    Plan {
        scope: scope.clone(),
        items,
        sensitive: true,
        parts,
        unproven: false,
    }
}

/// The configuration directory of the one service `name`, as a copy takes it.
fn of_service(grounds: &Grounds, name: &str, declared: &[(String, String)]) -> Item {
    Item {
        source: grounds.service(name),
        archive_path: format!("{}/{name}", area::SERVICES),
        label: configuration_of(name),
        left_out: rebuilt(Some(name), declared),
    }
}

/// What one service's configuration is called, as a part of a copy.
fn configuration_of(service: &str) -> String {
    format!("{service} configuration")
}

/// The area the entry at `entry` inside an archive belongs to, named, from the
/// `(archive path, label)` of each area a plan or manifest lists: a service's own where the
/// entry is inside the services area. Nothing for an entry no area holds.
#[must_use]
pub(crate) fn part(entry: &str, areas: &[(String, String)]) -> Option<String> {
    let entry: Vec<&str> = entry
        .split('/')
        .filter(|step| !step.is_empty() && *step != ".")
        .collect();
    let (holding, label) = areas
        .iter()
        .filter(|(holding, _)| {
            let steps: Vec<&str> = holding.split('/').collect();
            entry.starts_with(&steps)
        })
        .max_by_key(|(holding, _)| holding.len())?;
    match entry.get(1) {
        Some(service) if holding == area::SERVICES => Some(configuration_of(service)),
        _ => Some(label.clone()),
    }
}

/// Where each archived area is written back to on this machine's layout.
///
/// The mirror of what [`plan`] reads from — the same [`Grounds`] for each area — so
/// a capture and a restore cannot drift onto different places for the same thing. The
/// restore hands these to the archive reader, which unpacks each member under
/// the directory its area names and commits the areas in this order: lemonfiber's
/// configuration last.
#[must_use]
pub fn destinations(grounds: &Grounds) -> Vec<(String, PathBuf)> {
    std::iter::once((area::SERVICES.to_owned(), grounds.services()))
        .chain(grounds.restored())
        .chain([(
            area::CONFIG.to_owned(),
            grounds.configuration().to_path_buf(),
        )])
        .collect()
}

/// Where a restore of `scope` may write: each path inside the archive an entry must lie
/// under, with the directory its area unpacks into. A single service's restore writes
/// that service's configuration alone, and an existing setup's nowhere.
#[must_use]
pub fn restored_areas(grounds: &Grounds, scope: &Scope) -> Vec<(String, PathBuf)> {
    match scope {
        Scope::WholeStack => destinations(grounds),
        Scope::Service { name } => {
            vec![(format!("{}/{name}", area::SERVICES), grounds.services())]
        }
        Scope::Existing { .. } => Vec::new(),
    }
}

impl Plan {
    /// This plan judged by each service of `known` it covers, without what `declared` says
    /// it rebuilds, where `ran` says which of them have run and `asked` whether that could
    /// be asked after at all.
    #[must_use]
    pub(crate) fn proven_by(
        self,
        grounds: &Grounds,
        known: &BTreeSet<String>,
        declared: &[(String, String)],
        ran: &BTreeMap<String, Ran>,
        asked: bool,
    ) -> Self {
        let covered =
            |name: &String| !matches!(&self.scope, Scope::Service { name: one } if one != name);
        let parts = known
            .iter()
            .filter(|name| covered(name))
            .map(|name| Part {
                item: of_service(grounds, name, declared),
                service: Some(name.clone()),
                ran: ran.get(name).cloned(),
            })
            .collect();
        Self {
            parts,
            unproven: !asked,
            ..self
        }
    }

    /// Each area this plan copies, as its path inside the archive and its label.
    #[must_use]
    pub fn areas(&self) -> Vec<(String, String)> {
        self.items
            .iter()
            .map(|item| (item.archive_path.clone(), item.label.clone()))
            .collect()
    }

    /// This plan with only the items `held` names, and what it holds nothing of is called:
    /// each item of an area nothing is held of, and each of `empty` in any other.
    #[must_use]
    pub fn holding(self, held: Vec<Item>, empty: &[Item]) -> (Self, Vec<String>) {
        let bare = |item: &&Item| {
            !held
                .iter()
                .any(|one| area_of(&one.archive_path) == area_of(&item.archive_path))
        };
        let missing = self
            .items
            .iter()
            .filter(bare)
            .chain(empty.iter().filter(|item| !bare(item)))
            .map(|item| item.label.clone())
            .collect();
        (
            Self {
                items: held,
                ..self
            },
            missing,
        )
    }
}

/// The area `archive_path` lies in, each tree of an existing setup being one of its own.
fn area_of(archive_path: &str) -> &str {
    match archive_path.split_once('/') {
        Some((area, _)) if area != area::EXISTING => area,
        _ => archive_path,
    }
}
