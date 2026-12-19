//! Which of an installed plugin's services share its one network of joined siblings.

use crate::plugin::Installed;

/// The plugin whose network of joined siblings `service` of `installed` is on, where it
/// declares `joins` or a sibling names it there.
pub(super) fn siblings(installed: &Installed, service: &str) -> Option<String> {
    installed
        .services
        .iter()
        .any(|placed| {
            !placed.fields.joins.is_empty()
                && (placed.service == service
                    || placed.fields.joins.iter().any(|one| one == service))
        })
        .then(|| installed.plugin.clone())
}

/// Whether a sibling of `service` in `installed` names it in `joins`.
pub(super) fn named(installed: &Installed, service: &str) -> bool {
    installed
        .services
        .iter()
        .any(|placed| placed.fields.joins.iter().any(|one| one == service))
}
