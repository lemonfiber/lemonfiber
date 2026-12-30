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

/// One service's own directories, which the engine hands over with the owner of each file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// The service.
    pub name: String,
    /// Its configuration directory and its mount tree.
    pub directories: Vec<Item>,
}

/// What a capture will copy, decided from the layout and the scope alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The scope this plan covers.
    pub scope: Scope,
    /// Each thing read as the operator, in a stable order.
    pub items: Vec<Item>,
    /// Each service whose own directories are copied, in the order of their names.
    pub services: Vec<Served>,
    /// Whether the captured set carries credentials, and so is sensitive.
    pub sensitive: bool,
    /// Each part of it that is judged by itself.
    pub parts: Vec<Part>,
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
    /// The mount tree each service has beside its configuration directory.
    pub const MOUNTS: &str = "mounts";
    /// The materialised stack: the project and what lemonfiber writes beside it.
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
            let beside = |within: PathBuf, area: &str, label: &str| Item {
                left_out: Grounds::directories(&within)
                    .into_iter()
                    .map(PathBuf::from)
                    .collect(),
                source: within,
                archive_path: area.to_owned(),
                label: label.to_owned(),
            };
            [
                Item {
                    source: grounds.configuration().to_path_buf(),
                    archive_path: area::CONFIG.to_owned(),
                    label: "lemonfiber configuration".to_owned(),
                    left_out: grounds.beside_configuration(),
                },
                beside(grounds.services(), area::SERVICES, CONFIGURATION),
                beside(grounds.mounts(), area::MOUNTS, MOUNTED),
            ]
            .into_iter()
            .chain(grounds.stack())
            .collect()
        }
        Scope::Service { .. } => Vec::new(),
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

    let services = match scope {
        Scope::WholeStack => grounds.standing().into_iter().collect(),
        Scope::Service { name } => vec![name.clone()],
        Scope::Existing { .. } => Vec::new(),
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
        services: services
            .into_iter()
            .map(|name| Served {
                directories: vec![
                    of_service(grounds, &name, declared),
                    beside_it(grounds, &name),
                ],
                name,
            })
            .collect(),
        sensitive: true,
        parts,
    }
}

/// The configuration directory of the one service `name`, as a copy takes it.
fn of_service(grounds: &Grounds, name: &str, declared: &[(String, String)]) -> Item {
    Item {
        source: grounds.service(name),
        archive_path: format!("{}/{name}", area::SERVICES),
        label: configuration_of(name),
        left_out: rebuilt(name, declared),
    }
}

/// The mount tree of the one service `name`, as a copy takes it.
fn beside_it(grounds: &Grounds, name: &str) -> Item {
    Item {
        source: grounds.mounted(name),
        archive_path: format!("{}/{name}", area::MOUNTS),
        label: mounted_of(name),
        left_out: Vec::new(),
    }
}

/// What every service's configuration is called together.
const CONFIGURATION: &str = "service configuration";

/// What every service's mount tree is called together.
const MOUNTED: &str = "service mounted files";

/// What one service's configuration is called, as a part of a copy.
fn configuration_of(service: &str) -> String {
    format!("{service} configuration")
}

/// What one service's mount tree is called, as a part of a copy.
fn mounted_of(service: &str) -> String {
    format!("{service} mounted files")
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
        Some(service) if holding == area::MOUNTS => Some(mounted_of(service)),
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
pub fn destinations(grounds: &Grounds) -> Vec<Area> {
    let ours = grounds.restored().into_iter().chain([(
        area::CONFIG.to_owned(),
        grounds.configuration().to_path_buf(),
    )]);
    served(grounds)
        .into_iter()
        .chain(ours.map(|(within, target)| Area {
            within,
            target,
            is_served: false,
        }))
        .collect()
}

/// An area a restore writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    /// The path inside the archive each entry of it lies under.
    pub within: String,
    /// The directory it unpacks into.
    pub target: PathBuf,
    /// Whether each directory in it is a service's own, which the engine puts back.
    pub is_served: bool,
}

impl Area {
    /// Whether a service could be called `name`.
    #[must_use]
    pub fn names_a_service(name: &str) -> bool {
        lemonfiber_manifest::container::is_label(name)
    }
}

/// Each area holding services' own directories, with where on this machine they lie.
fn served(grounds: &Grounds) -> [Area; 2] {
    [
        (area::SERVICES, grounds.services()),
        (area::MOUNTS, grounds.mounts()),
    ]
    .map(|(within, target)| Area {
        within: within.to_owned(),
        target,
        is_served: true,
    })
}

/// The one service `name` as a restore puts it back: each directory it may have, wherever the
/// archive has it from.
#[must_use]
pub(crate) fn returning(grounds: &Grounds, name: &str) -> Served {
    Served {
        name: name.to_owned(),
        directories: vec![of_service(grounds, name, &[]), beside_it(grounds, name)],
    }
}

/// Where a restore of `scope` may write: each path inside the archive an entry must lie
/// under, with the directory its area unpacks into. A single service's restore writes
/// that service's own directories alone, and an existing setup's nowhere.
#[must_use]
pub fn restored_areas(grounds: &Grounds, scope: &Scope) -> Vec<Area> {
    match scope {
        Scope::WholeStack => destinations(grounds),
        Scope::Service { name } => served(grounds)
            .into_iter()
            .map(|area| Area {
                within: format!("{}/{name}", area.within),
                ..area
            })
            .collect(),
        Scope::Existing { .. } => Vec::new(),
    }
}

impl Plan {
    /// This plan judged by each service of `known` it covers, without what `declared` says
    /// it rebuilds, where `ran` says which of them have run.
    #[must_use]
    pub(crate) fn proven_by(
        self,
        grounds: &Grounds,
        known: &BTreeSet<String>,
        declared: &[(String, String)],
        ran: &BTreeMap<String, Ran>,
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
        Self { parts, ..self }
    }

    /// Each area this plan copies, as its path inside the archive and its label: of the whole
    /// stack the services' directories together, and of one service each by itself.
    #[must_use]
    pub fn areas(&self) -> Vec<(String, String)> {
        let of = |item: &Item| (item.archive_path.clone(), item.label.clone());
        let mut areas: Vec<(String, String)> = self.items.iter().map(of).collect();
        for directory in self.services.iter().flat_map(|one| &one.directories) {
            let area = match (&self.scope, area_of(&directory.archive_path)) {
                (Scope::WholeStack, area::SERVICES) => (area::SERVICES, CONFIGURATION),
                (Scope::WholeStack, area::MOUNTS) => (area::MOUNTS, MOUNTED),
                _ => (directory.archive_path.as_str(), directory.label.as_str()),
            };
            let area = (area.0.to_owned(), area.1.to_owned());
            if !areas.contains(&area) {
                areas.push(area);
            }
        }
        areas
    }

    /// This plan with only the items `held` and the `services` a copy holds something of,
    /// and what it holds nothing of is called: each item of an area nothing is held of, and
    /// each of `empty` in any other. A stack may well have no service with a mount tree, so
    /// that none has is not named.
    #[must_use]
    pub fn holding(
        self,
        held: Vec<Item>,
        services: Vec<Served>,
        empty: &[Item],
    ) -> (Self, Vec<String>) {
        let bare = |item: &&Item| {
            !held
                .iter()
                .chain(services.iter().flat_map(|one| &one.directories))
                .any(|one| area_of(&one.archive_path) == area_of(&item.archive_path))
        };
        let missing = self
            .items
            .iter()
            .filter(|item| item.archive_path != area::MOUNTS)
            .filter(bare)
            .chain(empty.iter().filter(|item| !bare(item)))
            .map(|item| item.label.clone())
            .collect();
        (
            Self {
                items: held,
                services,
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
