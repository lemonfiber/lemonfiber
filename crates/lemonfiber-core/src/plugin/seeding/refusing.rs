//! What is refused of the starting files a plugin's source ships, by an install, by an update
//! and by every command its author runs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_plugin::seeding::MOST_PLACEHOLDERS;
use lemonfiber_plugin::{Manifest, Violation};

use super::{Shipped, shipped};
use crate::plugin::stating::placeholding;

/// Everything refused of the starting files the source at `root` ships for the services of
/// `manifest`: the files themselves, whatever else lies in their tree, and each file a
/// recording lays in place of one. An install, an update and every command the plugin's
/// author runs refuse this alike.
#[must_use]
pub(crate) fn unshippable(manifest: &Manifest, root: &Path) -> Vec<Violation> {
    let services = || manifest.services.iter().map(|service| service.id.as_str());
    let mut found = match shipped(services(), root) {
        Ok(files) => refused(manifest, &files),
        Err(message) => vec![Violation {
            location: crate::project::entry::CONFIGURATION_TREE.to_owned(),
            message,
        }],
    };
    found.extend(strays(services(), root));
    found.extend(super::recorded::refused(manifest, root));
    found
}

/// Every entry of the configuration tree of the source at `source` that is not the
/// directory of one of `services`, refused naming its path.
pub(super) fn strays<'a>(
    services: impl IntoIterator<Item = &'a str>,
    source: &Path,
) -> Vec<Violation> {
    let tree = crate::project::entry::CONFIGURATION_TREE;
    let declared: BTreeSet<&str> = services.into_iter().collect();
    let mut found: Vec<String> = std::fs::read_dir(source.join(tree))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
            (!directory || !declared.contains(name.as_str())).then(|| format!("{tree}/{name}"))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|location| Violation {
            location,
            message: format!(
                "is not the directory of a service the plugin declares, and a plugin ships \
                 starting files only under {tree}/<service id>/"
            ),
        })
        .collect()
}

/// What is wrong with any of the starting files `shipped` against `manifest`, each file on
/// its own and each service's files together.
fn refused(manifest: &Manifest, shipped: &[Shipped]) -> Vec<Violation> {
    shipped
        .iter()
        .flat_map(|file| {
            lemonfiber_plugin::seeding::refused(manifest, &file.service, &file.path, &file.bytes)
        })
        .chain(crowded(shipped))
        .chain(covered(manifest, shipped))
        .collect()
}

/// Each starting file shipped where its service's declared certificate or key is written.
pub(super) fn covered(manifest: &Manifest, shipped: &[Shipped]) -> Vec<Violation> {
    shipped
        .iter()
        .filter(|file| {
            manifest
                .services
                .iter()
                .filter(|service| service.id == file.service)
                .filter_map(|service| service.certificate.as_ref())
                .any(|laid| file.path == laid.key || file.path == laid.certificate)
        })
        .map(|file| Violation {
            location: format!("service {}.certificate", file.service),
            message: format!(
                "{} is a starting file, where lemonfiber writes the certificate it declares",
                file.path
            ),
        })
        .collect()
}

/// Each service whose starting files hold more placeholders in all than one may.
pub(super) fn crowded(shipped: &[Shipped]) -> Vec<Violation> {
    let mut counted: BTreeMap<&str, usize> = BTreeMap::new();
    for file in shipped {
        *counted.entry(&file.service).or_default() += placeholding(&file.bytes).len();
    }
    counted
        .into_iter()
        .filter(|(_, count)| *count > MOST_PLACEHOLDERS)
        .map(|(service, count)| Violation {
            location: format!("config/{service}"),
            message: format!(
                "holds {count} placeholders, past the {MOST_PLACEHOLDERS} a service's starting \
                 files may hold"
            ),
        })
        .collect()
}
