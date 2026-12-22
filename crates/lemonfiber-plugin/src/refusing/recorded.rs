//! The files a service is started over in its recordings alone.

use std::path::{Component, Path};

use super::held::CONFIGURED;
use crate::schema::Service;
use crate::standing_in::beneath;
use crate::Violation;

/// Each directory of a plugin's source a bundle carries whole, with what becomes of a file
/// in it.
const CARRIED: [(&str, &str); 2] = [
    (
        CONFIGURED,
        "where a file is a starting file an install writes and a bundle carries",
    ),
    (
        "conformance/",
        "where a file is a conformance recording a bundle carries",
    ),
];

/// Whether each file `service` is recorded over, beside its starting files or in place of
/// one, lies at a path beneath its configuration directory, comes from a path beneath the
/// plugin's source no install writes and no bundle carries, and is laid on a service a
/// recording starts.
pub(super) fn laid(service: &Service, found: &mut Vec<Violation>) {
    let beside = service
        .recorded_files
        .iter()
        .map(|laid| ("recorded_files", laid));
    let replacing = service
        .recorded_replacements
        .iter()
        .map(|laid| ("recorded_replacements", laid));
    for (table, (path, file)) in beside.chain(replacing) {
        let location = format!("service {}.{table}.{path}", service.id);
        let mut refused = |message: String| {
            found.push(Violation {
                location: location.clone(),
                message,
            });
        };
        if !beneath(path) {
            refused(format!(
                "is laid at {path}, which is not a path beneath the service's configuration \
                 directory"
            ));
        }
        if !beneath(file) {
            refused(format!(
                "is read from {file}, which is not a path beneath the plugin's source"
            ));
        }
        if let Some((directory, kept)) = carried(file) {
            refused(format!("is read from {file}, beneath {directory}, {kept}"));
        }
        if service.schedule.is_some() {
            refused(
                "is laid on a service that declares schedule, which a recording never starts"
                    .to_owned(),
            );
        }
    }
}

/// The directory of [`CARRIED`] that `file` is or lies beneath, compared by the steps of its
/// path, with what becomes of a file in it.
fn carried(file: &str) -> Option<(&'static str, &'static str)> {
    let first = Path::new(file)
        .components()
        .find(|step| *step != Component::CurDir)?;
    CARRIED
        .into_iter()
        .find(|(directory, _)| Path::new(directory).components().next() == Some(first))
}

#[cfg(test)]
mod tests;
