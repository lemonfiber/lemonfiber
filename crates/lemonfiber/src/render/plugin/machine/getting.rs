//! What a plugin's services get at that they did not before, and what an update takes away.

use lemonfiber_core::plugin::access::Kind;
use lemonfiber_core::plugin::{Access, Install};
use lemonfiber_words::text::plain;

use super::super::super::Lines;

/// The kinds an install states in sections of their own, with what approving them takes.
const APART: [Kind; 4] = [
    Kind::ServiceFiles,
    Kind::KernelCapability,
    Kind::Device,
    Kind::DeviceGroup,
];

/// Everything `install` gives its services and takes from them, set against the version
/// installed where it is an `update`; nothing where neither changes.
pub(super) fn at(install: &Install, update: bool) -> Lines {
    let done = install.recorded;
    let mut lines = listed(
        match (update, done) {
            (true, true) => "What it can do now that it could not before:",
            (true, false) => "What it would be able to do that it cannot now:",
            (false, true) => "What it can do on this machine:",
            (false, false) => "What it would be able to do on this machine:",
        },
        if done { "can" } else { "would" },
        install
            .gets
            .iter()
            .filter(|one| update || !APART.iter().any(|kind| kind.name() == one.kind)),
    );
    for one in &install.common {
        let services: Vec<String> = one.services.iter().map(|named| plain(named)).collect();
        lines.spaced(format!("    {} {}.", services.join(", "), plain(&one.said)));
    }
    lines.extend(listed(
        if done {
            "What it can no longer do:"
        } else {
            "What it would no longer be able to do:"
        },
        if done {
            "can no longer"
        } else {
            "would no longer"
        },
        install.loses.iter(),
    ));
    lines
}

/// `accesses` under `heading`, each as its service and what it says of itself, whatever its
/// kind; nothing where there are none.
fn listed<'a>(heading: &str, how: &str, accesses: impl Iterator<Item = &'a Access>) -> Lines {
    let mut lines = Lines::default();
    for (at, one) in accesses.enumerate() {
        if at == 0 {
            lines.spaced(format!("    {heading}"));
        }
        lines.put(format!(
            "      {} {how} {}",
            plain(&one.service),
            plain(&one.said)
        ));
        if let Some(before) = &one.before {
            lines.put(format!("        before: {}", plain(before)));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
