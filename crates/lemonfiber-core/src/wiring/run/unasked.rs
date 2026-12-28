//! The refusal of a choice for a capability nothing installed here asks for, naming the part
//! of this build that would ask for it and what installs that part.

use lemonfiber_bundled::{Pinned, Stage, PINNED};
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::error::codes::wire::NOTHING_ASKS;
use crate::error::{Problem, Remedy};
use crate::plugin::Installed;

/// What would ask for a capability once it is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Asker {
    /// What people call it.
    name: String,
    /// What installs it.
    installed_by: Installing,
}

/// What installs a part this build carries.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Installing {
    /// A start of these forms: every form the last start named, since a start replaces the
    /// record of them, and the one that holds the part.
    Starting {
        /// The forms, as the command names them.
        forms: Vec<String>,
        /// Whether the last start named any of them.
        beside: bool,
    },
    /// The operator asking for the plugin of this id.
    Asking(String),
}

/// Why nothing fills `capability` by choice on this machine, over the stack `manifest` with
/// `installed` in it.
pub(super) fn problem(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    capability: &str,
) -> Problem {
    let returning = crate::autostart::run::load(ctx);
    let running = if returning.halted() {
        &[]
    } else {
        returning.last_run()
    };
    let asker = started(
        (ctx, manifest),
        &asking(PINNED, installed, capability),
        running,
    );
    said(capability, asker.as_ref())
}

/// Each of `pinned` that is not among `installed` and asks for `capability`, with its name.
fn asking<'a>(
    pinned: &'a [Pinned],
    installed: &[Installed],
    capability: &str,
) -> Vec<(&'a Pinned, String)> {
    pinned
        .iter()
        .filter(|one| {
            !installed
                .iter()
                .any(|held| held.plugin == one.first_party.plugin)
        })
        .filter_map(|one| {
            let part = lemonfiber_plugin::Manifest::from_toml(one.copy).ok()?;
            part.asking
                .iter()
                .any(|ask| ask.capability == capability)
                .then_some((one, part.plugin.name))
        })
        .collect()
}

/// The one of `asking` that the smallest start beside the forms `running` installs, with that
/// start, or else the first the operator can ask for.
fn started(
    (ctx, manifest): (&Ctx, &Manifest),
    asking: &[(&Pinned, String)],
    running: &[String],
) -> Option<Asker> {
    let starts = manifest.forms.iter().filter_map(|form| {
        let mut forms = running.to_vec();
        if !forms.contains(&form.id) {
            forms.push(form.id.clone());
        }
        let plan =
            crate::stack::closure::resolve(manifest, &forms, ctx.settings.supported()).ok()?;
        let (_, name) = asking.iter().find(|(part, _)| {
            part.stage == Some(Stage::Installed)
                && plan
                    .services
                    .iter()
                    .any(|service| service == part.first_party.plugin)
        })?;
        Some((plan.services.len(), name, forms))
    });
    let smallest = starts.min_by_key(|(size, ..)| *size);
    smallest
        .map(|(_, name, forms)| Asker {
            name: name.clone(),
            installed_by: Installing::Starting {
                forms,
                beside: !running.is_empty(),
            },
        })
        .or_else(|| {
            let (part, name) = asking
                .iter()
                .find(|(part, _)| part.stage == Some(Stage::Offered))?;
            Some(Asker {
                name: name.clone(),
                installed_by: Installing::Asking(part.first_party.plugin.to_owned()),
            })
        })
}

/// The refusal of a choice for `capability`, which `asker` would ask for.
fn said(capability: &str, asker: Option<&Asker>) -> Problem {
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
    let name = &asker.name;
    let (when, remedy) = match &asker.installed_by {
        Installing::Starting { forms, beside } => (
            "lemonfiber installs it when you first start a form that holds it",
            Remedy::new(if *beside {
                format!("Start {name} beside what runs now, then choose again")
            } else {
                format!("Start a form that holds {name}, then choose again")
            })
            .with_detail(format!("lemonfiber up {}", forms.join(" "))),
        ),
        Installing::Asking(plugin) => (
            "it is installed only when you ask for it",
            Remedy::new(format!("Install {name}, then choose again"))
                .with_detail(format!("lemonfiber plugin install {plugin}")),
        ),
    };
    Problem::new(
        NOTHING_ASKS,
        format!("nothing installed here asks for {capability} yet"),
        format!("Nothing was changed.{job} {name} asks for it, and {when}."),
        remedy,
    )
    .or_try(listing)
}

#[cfg(test)]
mod tests;
