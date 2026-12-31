//! The refusal of a choice for a capability nothing installed here asks for, naming the part
//! of this build that would ask for it and what installs that part.

use lemonfiber_bundled::Pinned;
use lemonfiber_manifest::Manifest;

use super::bringing::{brought, carried, Bringing};
use crate::app::Ctx;
use crate::error::codes::wire::NOTHING_ASKS;
use crate::error::{Problem, Remedy};
use crate::plugin::Installed;

/// Why nothing fills `capability` by choice on this machine, over the stack `manifest` with
/// `installed` in it.
pub(super) fn problem(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    capability: &str,
) -> Problem {
    let asker = brought(ctx, manifest, &asking(installed, capability));
    said(capability, asker.as_ref())
}

/// Each part this build carries that is not among `installed` and asks for `capability`, with
/// its name.
fn asking(installed: &[Installed], capability: &str) -> Vec<(&'static Pinned, String)> {
    carried(installed, &|part| {
        part.asking.iter().any(|ask| ask.capability == capability)
    })
}

/// The refusal of a choice for `capability`, which `asker` would ask for.
fn said(capability: &str, asker: Option<&Bringing>) -> Problem {
    let listing = Remedy::new("See what this stack wires to what").with_detail("lemonfiber wiring");
    let Some(asker) = asker else {
        return Problem::new(
            NOTHING_ASKS,
            format!("nothing in this stack asks for {capability}"),
            "Nothing was changed. Choosing who fills a capability nothing asks for would record \
             a setting no wiring reads.",
            listing,
        );
    };
    let job = lemonfiber_plugin::vocabulary::carried()
        .iter()
        .find(|one| one.name == capability)
        .map(|one| format!(" What fills it does this: {}", one.summary))
        .unwrap_or_default();
    let (name, when) = (&asker.name, asker.when());
    Problem::new(
        NOTHING_ASKS,
        format!("nothing installed here asks for {capability} yet"),
        format!("Nothing was changed.{job} {name} asks for it, and {when}."),
        asker.remedy(),
    )
    .or_try(listing)
}

#[cfg(test)]
mod tests;
