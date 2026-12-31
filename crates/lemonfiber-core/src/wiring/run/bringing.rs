//! A part this build carries that is not installed here, and what installs it.

use lemonfiber_bundled::{Pinned, Stage, PINNED};
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::error::Remedy;
use crate::plugin::Installed;

/// A part this build carries, and what installs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Bringing {
    /// What people call it.
    pub(super) name: String,
    /// What installs it.
    by: By,
}

/// What installs a part this build carries.
#[derive(Debug, Clone, PartialEq, Eq)]
enum By {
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

impl Bringing {
    /// When lemonfiber installs it.
    pub(super) fn when(&self) -> &'static str {
        match self.by {
            By::Starting { .. } => {
                "lemonfiber installs it when you first start a form that holds it"
            }
            By::Asking(_) => "it is installed only when you ask for it",
        }
    }

    /// What installs it, for the choice to be made again.
    pub(super) fn remedy(&self) -> Remedy {
        let name = &self.name;
        match &self.by {
            By::Starting { forms, beside } => Remedy::new(if *beside {
                format!("Start {name} beside what runs now, then choose again")
            } else {
                format!("Start a form that holds {name}, then choose again")
            })
            .with_detail(format!("lemonfiber up {}", crate::shell::words(forms))),
            By::Asking(plugin) => Remedy::new(format!("Install {name}, then choose again"))
                .with_detail(format!(
                    "lemonfiber plugin install {}",
                    crate::shell::word(plugin)
                )),
        }
    }
}

/// Each part this build carries that is not among `installed` and whose manifest `holds`,
/// with its name.
pub(super) fn carried(
    installed: &[Installed],
    holds: &dyn Fn(&lemonfiber_plugin::Manifest) -> bool,
) -> Vec<(&'static Pinned, String)> {
    PINNED
        .iter()
        .filter(|one| {
            !installed
                .iter()
                .any(|held| held.plugin == one.first_party.plugin)
        })
        .filter_map(|one| {
            let part = lemonfiber_plugin::Manifest::from_toml(one.copy).ok()?;
            holds(&part).then_some((one, part.plugin.name))
        })
        .collect()
}

/// The one of `parts` that the smallest start beside what the last start named installs, with
/// that start, or else the first the operator can ask for.
pub(super) fn brought(
    ctx: &Ctx,
    manifest: &Manifest,
    parts: &[(&Pinned, String)],
) -> Option<Bringing> {
    let returning = crate::autostart::run::load(ctx);
    let running = if returning.halted() {
        &[]
    } else {
        returning.last_run()
    };
    let starts = manifest.forms.iter().filter_map(|form| {
        let mut forms = running.to_vec();
        if !forms.contains(&form.id) {
            forms.push(form.id.clone());
        }
        let plan =
            crate::stack::closure::resolve(manifest, &forms, ctx.settings.supported()).ok()?;
        let (_, name) = parts.iter().find(|(part, _)| {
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
        .map(|(_, name, forms)| Bringing {
            name: name.clone(),
            by: By::Starting {
                forms,
                beside: !running.is_empty(),
            },
        })
        .or_else(|| {
            let (part, name) = parts
                .iter()
                .find(|(part, _)| part.stage == Some(Stage::Offered))?;
            Some(Bringing {
                name: name.clone(),
                by: By::Asking(part.first_party.plugin.to_owned()),
            })
        })
}
