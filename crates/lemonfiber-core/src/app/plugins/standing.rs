//! What the stack's wiring comes to with a plugin in it: what an install would leave
//! contested, and what the operator has chosen a plugin's service to stand in for.
//!
//! Apart from the verbs because both are readings of the wiring rather than steps of an
//! install — one is asked before an install or an update acts, and the other on the
//! read of what is installed.

use crate::plugin::{Installed, Register};

use super::super::Ctx;

/// Every capability the operator chose one of these plugins' services to fill.
///
/// Read off the recorded choices, so it answers for what the stack is doing now rather
/// than for what any plugin declared.
pub(crate) fn substituted(
    installed: &[Installed],
    chosen: &crate::wiring::Chosen,
) -> Vec<crate::plugin::Substituted> {
    chosen
        .choices()
        .filter_map(|(capability, service)| {
            installed
                .iter()
                .find(|one| one.services.iter().any(|placed| placed.service == service))
                .map(|one| crate::plugin::Substituted {
                    plugin: one.plugin.clone(),
                    capability: capability.to_owned(),
                    service: service.to_owned(),
                })
        })
        .collect()
}

/// What installing a plugin would do to the wiring: the asks it would leave contested
/// and the asks its own services would make.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Standing {
    /// Every ask that installing it would leave contested and that is not contested now.
    pub(crate) contests: Vec<crate::wiring::Contest>,
    /// Every capability its services provide that another service goes on filling.
    pub(crate) idle: Vec<crate::wiring::StandingBy>,
    /// Every ask its services would make, as each would then stand.
    pub(crate) asks: Vec<crate::wiring::Wired>,
    /// Each running service of another part it would stop and start again.
    pub(crate) restarts: Vec<String>,
}

/// The services held back once `would` is installed beside `others`, each with what it
/// waits for.
pub(crate) fn waiting(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    others: &[Installed],
    would: &Installed,
) -> Vec<crate::model::Waiting> {
    let installed: Vec<Installed> = others
        .iter()
        .filter(|one| one.plugin != would.plugin)
        .chain(std::iter::once(would))
        .cloned()
        .collect();
    crate::settings::run::waiting(ctx, manifest, &installed)
}

/// What installing `would` beside `beside` would do to the wiring.
///
/// Read against the stack as it stands and the plugins already installed, so the answer
/// is about this machine: an ask a plugin installed earlier has already contested is
/// not this install's doing, and is not laid at its door. An update joins `beside`, which is
/// `held` without the version it replaces.
pub(crate) fn standing(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    (held, beside): (&Register, &Register),
    would: &Installed,
) -> Standing {
    let chosen = super::super::targets::chosen_fillers(ctx);
    Standing {
        contests: crate::wiring::contested_by(
            manifest,
            (held.installed(), beside.installed()),
            would,
            &chosen,
        ),
        idle: crate::wiring::standing_by(manifest, beside.installed(), would, &chosen),
        asks: crate::wiring::asked_by(manifest, beside.installed(), would, &chosen),
        restarts: Vec::new(),
    }
}

/// `standing_by`, each saying whether the service that fills its capability runs now, with
/// the upstream it fronts where it is an adapter among `installed`. Nothing is said where the
/// engine cannot be asked, nor of one that runs only at the times it names.
pub(crate) async fn met(
    ctx: &Ctx,
    installed: &[Installed],
    standing_by: Vec<crate::wiring::StandingBy>,
) -> Vec<crate::wiring::StandingBy> {
    if standing_by.is_empty() {
        return standing_by;
    }
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return standing_by;
    };
    let scheduled = crate::scheduled::of(ctx, installed);
    let running = |filler: &str| {
        let upstream =
            crate::wiring::behind(installed, filler).map(|placed| placed.service.as_str());
        let mut staying = std::iter::once(filler)
            .chain(upstream)
            .filter(|service| !scheduled.iter().any(|one| one.service == *service))
            .peekable();
        staying.peek()?;
        Some(staying.all(|service| {
            containers.iter().any(|one| {
                one.service == service && one.lifecycle == crate::ports::docker::Lifecycle::Running
            })
        }))
    };
    standing_by
        .into_iter()
        .map(|one| crate::wiring::StandingBy {
            running: running(&one.filler.service),
            ..one
        })
        .collect()
}
