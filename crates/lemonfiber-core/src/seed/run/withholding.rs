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
/// it waits for.
pub(super) fn held_out(
    services: &mut Vec<lemonfiber_manifest::Service>,
    installed: &mut [crate::plugin::Installed],
    waiting: &[crate::model::Waiting],
) {
    let held = |id: &str| waiting.iter().any(|one| one.service == id);
    services.retain(|service| !held(&service.id));
    for one in installed {
        one.services.retain(|placed| !held(&placed.service));
    }
}

/// What a pass acts on of `manifest` and what `register` records as installed: each less
/// what the operator declared unmanaged, with a settled line for each one so declared.
pub(super) fn acted_on(
    ctx: &crate::app::Ctx,
    manifest: &mut lemonfiber_manifest::Manifest,
    register: &crate::plugin::Register,
) -> (Vec<crate::plugin::Installed>, Vec<crate::seed::Wiring>) {
    let mut observed = withheld(&mut manifest.services, &ctx.settings.unmanaged);
    let (installed, kept_back) = withheld_brought(register.installed(), &ctx.settings.unmanaged);
    observed.extend(kept_back);
    (installed, observed)
}

/// `manifest` and `installed` less every service held back among them, as a pass offers
/// them.
pub(super) fn offered(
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
pub(super) fn filled(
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

/// The pair of the stack's manifest and what is installed here.
type Managed = (lemonfiber_manifest::Manifest, Vec<crate::plugin::Installed>);

/// The stack's manifest and what is installed here, each less what the operator declared
/// unmanaged; the same less every service held back among them; and who fills each ask
/// among those offered.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
fn read(
    ctx: &crate::app::Ctx,
) -> Result<(Managed, Managed, crate::wiring::Fillers), Box<crate::error::Problem>> {
    let mut manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|failure| Box::new(failure.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let (installed, _) = acted_on(ctx, &mut manifest, &register);
    let (offering, offered_installed) = offered(ctx, &manifest, &installed);
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = filled(ctx, &offering, &offered_installed, project.as_deref());
    Ok((
        (manifest, installed),
        (offering, offered_installed),
        fillers,
    ))
}

/// The stack's services and what is installed here, each less what the operator declared
/// unmanaged, and who fills each ask among them, as a pass reads them: nothing where the
/// stack or the record of what is installed cannot be read.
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
/// A service held back until it is given what it needs is among the services, so it is
/// watched and measured while it waits, and fills no ask.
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
    let ((manifest, installed), _, fillers) = read(ctx)?;
    Ok((manifest.services, installed, fillers))
}

/// [`managed`], less every service held back until it is given what it needs, for what
/// asks a service itself and so must not ask one that waits.
pub(crate) fn offered_managed(
    ctx: &crate::app::Ctx,
) -> Option<(
    Vec<lemonfiber_manifest::Service>,
    Vec<crate::plugin::Installed>,
    crate::wiring::Fillers,
)> {
    let (_, (manifest, installed), fillers) = read(ctx).ok()?;
    Some((manifest.services, installed, fillers))
}

/// Who fills each ask as a seed pass settles it, less every service the operator keeps
/// unmanaged: nothing where the stack or the record of what is installed will not read,
/// since a pass acting outside a seed then cannot tell what it may act on.
pub(crate) fn settled_fillers(ctx: &crate::app::Ctx) -> Option<crate::wiring::Fillers> {
    read_managed(ctx).ok().map(|(_, _, fillers)| fillers)
}
