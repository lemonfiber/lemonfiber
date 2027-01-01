//! The files a plugin's services are recorded over in place of the starting files its source
//! ships, held to what a starting file is held to.

use std::path::Path;

use lemonfiber_plugin::{Manifest, Service, Violation};

use crate::plugin::program::{MOST_BYTES, Starting, shipped, shipped_at, sourced};

/// What is wrong with any file a service of `manifest` is recorded over in place of a
/// starting file: that its source at `root` ships none at the path, or that the file names a
/// secret no starting file of the service may. A file that is not there or cannot be read is
/// left to the recording that starts the service over it.
#[must_use]
pub(super) fn refused(manifest: &Manifest, root: &Path) -> Vec<Violation> {
    manifest
        .services
        .iter()
        .filter(|service| !service.recorded_replacements.is_empty())
        .flat_map(|service| replacing(manifest, service, root))
        .collect()
}

/// The same for one `service`, each refusal naming it and the path.
fn replacing(manifest: &Manifest, service: &Service, root: &Path) -> Vec<Violation> {
    let table = format!("service {}.recorded_replacements", service.id);
    let starting = Starting {
        root,
        service: &service.id,
    };
    let files = match shipped(Some(starting)) {
        Ok(files) => files,
        Err(message) => {
            return vec![Violation {
                location: table,
                message,
            }];
        }
    };
    service
        .recorded_replacements
        .iter()
        .flat_map(|(path, file)| {
            let messages = match shipped_at(&files, path) {
                Err(unshipped) => vec![unshipped],
                Ok(_) => named(manifest, &service.id, path, file, root),
            };
            let location = format!("{table}.{path}");
            messages.into_iter().map(move |message| Violation {
                location: location.clone(),
                message,
            })
        })
        .collect()
}

/// What is wrong with the secrets `file` names where it is written at `path` of `service`.
fn named(manifest: &Manifest, service: &str, path: &str, file: &str, root: &Path) -> Vec<String> {
    sourced(root, file, path, MOST_BYTES)
        .map(|bytes| lemonfiber_plugin::seeding::refused(manifest, service, path, &bytes))
        .unwrap_or_default()
        .into_iter()
        .map(|refused| format!("{file} {}", refused.message))
        .collect()
}

#[cfg(test)]
mod tests;
