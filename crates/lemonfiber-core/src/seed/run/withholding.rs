//! The services the operator declared unmanaged, taken out of a pass and said, and the
//! services held back until they are given what they need, kept out of who fills each ask.

use crate::error::Diagnose as _;

/// Take the services the operator declared unmanaged out of the manifest, and say what
/// was taken, in the words they gave for taking it.
///
/// Removed at the top of a pass rather than gated at each of the dozen places that
/// would otherwise write to one. A gate per write point is a gate somebody adds a thirteenth
/// write beside, and the promise being kept — that lemonfiber observes and never
/// writes — is one a thirteenth write breaks silently.
///
/// Reported rather than simply absent, and reported as settled information rather than
/// as drift: a run that said nothing about a service the operator asked it to leave
/// alone would be indistinguishable from one that forgot the service existed.
pub(super) fn withheld(
    services: &mut Vec<lemonfiber_manifest::Service>,
    declared: &[(String, String)],
) -> Vec<crate::seed::Wiring> {
    let mut observed = Vec::new();
    services.retain(|service| {
        let Some(because) = crate::unmanaged::covering(declared, &service.id) else {
            return true;
        };
        observed.push(crate::seed::Wiring::settled(
            service.name.clone(),
            crate::seed::State::Observed {
                reason: because.to_owned(),
            },
        ));
        false
    });
    observed
}

/// The same, for the services installed plugins brought: each one the operator declared
/// unmanaged is taken out of its plugin's record for the pass, and said.
///
/// A plugin's service is one this pass can write to — a plugin's curator is told about
/// its download clients as the stack's is — so the promise is the same one, and kept the
/// same way.
pub(super) fn withheld_brought(
    installed: &[crate::plugin::Installed],
    declared: &[(String, String)],
) -> (Vec<crate::plugin::Installed>, Vec<crate::seed::Wiring>) {
    let mut observed = Vec::new();
    let kept = installed
        .iter()
        .map(|one| {
            let mut one = one.clone();
            one.services.retain(|placed| {
                let Some(because) = crate::unmanaged::covering(declared, &placed.service) else {
                    return true;
                };
                observed.push(crate::seed::Wiring::settled(
                    placed.called().to_owned(),
                    crate::seed::State::Observed {
                        reason: because.to_owned(),
                    },
                ));
                false
            });
            one
        })
        .collect();
    (kept, observed)
}

/// Take every service held back until the operator gives what it needs out of `services`
/// and `installed`, the stack's and each plugin's, as who fills each ask is settled: it fills
/// no capability while it waits, and status, the doctor and each rehearsal name it with what
/// it waits for. So is every service a proof its plugin still owes is asked of, which is
/// neither asked nor started again until that proof holds.
pub(super) fn held_out(
    services: &mut Vec<lemonfiber_manifest::Service>,
    installed: &mut [crate::plugin::Installed],
    waiting: &[crate::model::Waiting],
) {
    let owing: Vec<String> = installed
        .iter()
        .flat_map(crate::plugin::Installed::owing)
        .collect();
    let held =
        |id: &str| waiting.iter().any(|one| one.service == id) || owing.iter().any(|one| one == id);
    services.retain(|service| !held(&service.id));
    for one in installed {
        one.services.retain(|placed| !held(&placed.service));
    }
}

/// The stack's services and what is installed here.
type Listed = (
    Vec<lemonfiber_manifest::Service>,
    Vec<crate::plugin::Installed>,
);

/// The stack and what is installed here, every service held back kept.
type Whole = (lemonfiber_manifest::Manifest, Vec<crate::plugin::Installed>);

/// What the outside watcher and the metrics targets are read over: the stack's services and
/// what is installed here with every service held back kept, and who answers at which
/// address among them all, which only the watcher's monitors are pointed at.
#[derive(Debug, Clone)]
pub(crate) struct Watched {
    /// The stack's services, every one held back kept.
    pub(crate) services: Vec<lemonfiber_manifest::Service>,
    /// What is installed here, every service held back kept.
    pub(crate) installed: Vec<crate::plugin::Installed>,
    /// Who fills each ask among them all, read for each service's address alone.
    pub(crate) addressed: crate::wiring::Fillers,
}

/// What the outside watcher is read over of `whole`, as [`acted_on`] keeps it, with the
/// stack's project at `project`.
pub(super) fn watching(
    ctx: &crate::app::Ctx,
    (manifest, installed): Whole,
    project: Option<&std::path::Path>,
) -> Watched {
    let addressed = filled(ctx, &manifest, &installed, project);
    Watched {
        services: manifest.services,
        installed,
        addressed,
    }
}

/// What a pass acts on of `manifest` and what `register` records as installed: each less
/// what the operator declared unmanaged and every service held back until it is given what
/// it needs, with a settled line for each one declared unmanaged; and the same with every
/// service held back kept, which only the outside watcher and the metrics targets are read
/// over, so a service that waits is watched and measured and is routed, shown, fronted and
/// asked nowhere.
pub(super) fn acted_on(
    ctx: &crate::app::Ctx,
    manifest: &mut lemonfiber_manifest::Manifest,
    register: &crate::plugin::Register,
) -> (
    Vec<crate::plugin::Installed>,
    Whole,
    Vec<crate::seed::Wiring>,
) {
    let mut observed = withheld(&mut manifest.services, &ctx.settings.unmanaged);
    let (mut installed, kept_back) =
        withheld_brought(register.installed(), &ctx.settings.unmanaged);
    observed.extend(kept_back);
    let watched = (manifest.clone(), installed.clone());
    let waiting = crate::settings::run::waiting(ctx, manifest, &installed);
    held_out(&mut manifest.services, &mut installed, &waiting);
    (installed, watched, observed)
}

/// `manifest` and `installed` less every service held back among them, as a pass offers
/// them.
pub(crate) fn offered(
    ctx: &crate::app::Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[crate::plugin::Installed],
) -> (lemonfiber_manifest::Manifest, Vec<crate::plugin::Installed>) {
    let waiting = crate::settings::run::waiting(ctx, manifest, installed);
    let mut manifest = manifest.clone();
    let mut installed = installed.to_vec();
    held_out(&mut manifest.services, &mut installed, &waiting);
    (manifest, installed)
}

/// Who fills each ask among `manifest` and `installed` with the stack's project at
/// `project`, as a pass settles it.
pub(crate) fn filled(
    ctx: &crate::app::Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[crate::plugin::Installed],
    project: Option<&std::path::Path>,
) -> crate::wiring::Fillers {
    crate::wiring::Fillers::of(
        manifest,
        installed,
        &crate::app::targets::chosen_fillers(ctx),
        project,
    )
    .numbered(crate::app::targets::ordinals(ctx))
}

/// What [`acted_on`] takes of the stack and what is installed here, and who fills each ask
/// among what it offers.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
fn read(
    ctx: &crate::app::Ctx,
) -> Result<(Listed, Whole, crate::wiring::Fillers), Box<crate::error::Problem>> {
    let mut manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|failure| Box::new(failure.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let (installed, watched, _) = acted_on(ctx, &mut manifest, &register);
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = filled(ctx, &manifest, &installed, project.as_deref());
    Ok(((manifest.services, installed), watched, fillers))
}

/// The stack's services and what is installed here, each less what the operator declared
/// unmanaged and every service held back until it is given what it needs, and who fills
/// each ask among them, as a pass reads them: nothing where the stack or the record of what
/// is installed cannot be read.
pub(crate) fn managed(
    ctx: &crate::app::Ctx,
) -> Option<(
    Vec<lemonfiber_manifest::Service>,
    Vec<crate::plugin::Installed>,
    crate::wiring::Fillers,
)> {
    read_managed(ctx).ok()
}

/// [`managed`], or why the stack or the record of what is installed cannot be read.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(crate) fn read_managed(
    ctx: &crate::app::Ctx,
) -> Result<
    (
        Vec<lemonfiber_manifest::Service>,
        Vec<crate::plugin::Installed>,
        crate::wiring::Fillers,
    ),
    Box<crate::error::Problem>,
> {
    let ((services, installed), _, fillers) = read(ctx)?;
    Ok((services, installed, fillers))
}

/// [`managed`] with every service held back kept among the services and what is installed,
/// for the outside watcher and the metrics targets alone, beside who fills each ask as a
/// pass settles it: a service that waits is watched at its address, shown down, and
/// measured, and fills no ask.
pub(crate) fn watched(ctx: &crate::app::Ctx) -> Option<(Watched, crate::wiring::Fillers)> {
    read_watched(ctx).ok()
}

/// [`watched`], or why the stack or the record of what is installed cannot be read.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(crate) fn read_watched(
    ctx: &crate::app::Ctx,
) -> Result<(Watched, crate::wiring::Fillers), Box<crate::error::Problem>> {
    let (_, whole, fillers) = read(ctx)?;
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    Ok((watching(ctx, whole, project.as_deref()), fillers))
}

/// Who fills each ask as a seed pass settles it, less every service the operator keeps
/// unmanaged: nothing where the stack or the record of what is installed will not read,
/// since a pass acting outside a seed then cannot tell what it may act on.
pub(crate) fn settled_fillers(ctx: &crate::app::Ctx) -> Option<crate::wiring::Fillers> {
    read_managed(ctx).ok().map(|(_, _, fillers)| fillers)
}
