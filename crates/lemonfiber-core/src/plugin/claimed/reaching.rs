//! Which services of a manifest have to reach the core from behind a fence.

use lemonfiber_plugin::Manifest;

use crate::plugin::{Reaching, Ungenerated};

/// Each service of `manifest` that reaches the core from behind its fence, beside the stack this
/// build pins and nothing else, with the approval that lets it.
///
/// # Errors
///
/// Where that stack cannot be read.
pub(super) fn reaching_the_core(manifest: &Manifest) -> Result<Vec<Reaching>, Ungenerated> {
    let stack = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK)?;
    let mut would = crate::plugin::Installed::of(manifest);
    would.granted = crate::project::reaching_the_core(
        &stack,
        std::slice::from_ref(&would),
        &crate::wiring::Chosen::read(None),
        &|_| None,
    )
    .into_iter()
    .map(|(_, need)| need)
    .collect();
    Ok(would.let_through())
}
