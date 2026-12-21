//! The files a service is started over in its recordings alone.

use crate::schema::Service;
use crate::standing_in::beneath;
use crate::Violation;

/// Whether each file `service` is recorded over, beside its starting files or in place of
/// one, lies at a path beneath its configuration directory, comes from a path beneath the
/// plugin's source, and is laid on a service a recording starts.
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
        if service.schedule.is_some() {
            refused(
                "is laid on a service that declares schedule, which a recording never starts"
                    .to_owned(),
            );
        }
    }
}

#[cfg(test)]
mod tests;
