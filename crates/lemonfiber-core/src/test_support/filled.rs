//! The shipped stack's fillers, its services and what is installed beside them as a test
//! declares them.

use super::stack;

/// The shipped stack's fillers with `services` as its services and `installed` beside
/// them, written at `project`, trusting `trusted` as first-party.
pub(crate) fn stack_fillers(
    services: Vec<lemonfiber_manifest::Service>,
    installed: &[crate::plugin::Installed],
    project: Option<&std::path::Path>,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> crate::wiring::Fillers {
    stack_fillers_choosing(
        services,
        installed,
        (project, trusted),
        &crate::wiring::Chosen::default(),
    )
}

/// As [`stack_fillers`], settled as `chosen` says.
pub(crate) fn stack_fillers_choosing(
    services: Vec<lemonfiber_manifest::Service>,
    installed: &[crate::plugin::Installed],
    (project, trusted): (
        Option<&std::path::Path>,
        &[crate::plugin::first_party::FirstParty],
    ),
    chosen: &crate::wiring::Chosen,
) -> crate::wiring::Fillers {
    stack()
        .manifest()
        .map(|mut manifest| {
            manifest.services = services;
            crate::wiring::Fillers::trusting(&manifest, installed, chosen, project, trusted)
        })
        .unwrap_or_default()
}
