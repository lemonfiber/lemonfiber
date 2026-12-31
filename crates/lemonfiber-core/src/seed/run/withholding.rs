//! The services the operator declared unmanaged, taken out of a pass and said, and the
//! services held back until they are given what they need, kept out of who fills each ask.

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::Diagnose as _;

/// What the operator declared unmanaged here: each service a declaration names, and each
/// adapter that writes one of them.
///
/// Taken out at the top of a pass rather than gated at each of the dozen places that
/// would otherwise write to one. A gate per write point is a gate somebody adds a thirteenth
/// write beside, and the promise being kept — that lemonfiber observes and never
/// writes — is one a thirteenth write breaks silently.
///
/// An adapter goes with the service it stands in front of, since writing over its contract
/// writes that service. The rule for what a name covers stays [`crate::unmanaged`]'s: the
/// adapter is found by what it writes, never by how it is spelled. A declaration naming an
/// adapter alone takes out that adapter, and with it every write made through it, and leaves
/// the service behind it in the pass.
///
/// Reported rather than simply absent, and reported as settled information rather than
/// as drift: a run that said nothing about a service the operator asked it to leave
/// alone would be indistinguishable from one that forgot the service existed. Each service
/// is said once, by the declaration that names it, and an adapter that goes with it is not.
#[derive(Debug, Default)]
pub(super) struct LeftAlone {
    /// Each of them, by id.
    pub(super) ids: BTreeSet<String>,
    /// A settled line for each service a declaration names, in the words given for it.
    pub(super) observed: Vec<crate::seed::Wiring>,
}

impl LeftAlone {
    /// What `declared` leaves to the operator among the stack's `services` and those the
    /// `installed` plugins brought.
    pub(super) fn among(
        services: &[lemonfiber_manifest::Service],
        installed: &[crate::plugin::Installed],
        declared: &[(String, String)],
    ) -> Self {
        let mut alone = Self::default();
        let brought = || installed.iter().flat_map(|one| &one.services);
        let named = services
            .iter()
            .map(|service| (&service.id, service.name.as_str()))
            .chain(brought().map(|placed| (&placed.service, placed.called())));
        for (id, name) in named {
            let Some(because) = crate::unmanaged::covering(declared, id) else {
                continue;
            };
            if alone.ids.insert(id.clone()) {
                alone.observed.push(crate::seed::Wiring::settled(
                    name.to_owned(),
                    crate::seed::State::Observed {
                        reason: because.to_owned(),
                    },
                ));
            }
        }
        let adapters: Vec<String> = brought()
            .filter(|placed| written_through(placed).any(|service| alone.ids.contains(service)))
            .map(|placed| placed.service.clone())
            .collect();
        alone.ids.extend(adapters);
        alone
    }

    /// Take each of them out of the stack's `services` and of its plugin's record in
    /// `installed`.
    pub(super) fn out_of(
        &self,
        services: &mut Vec<lemonfiber_manifest::Service>,
        installed: &mut [crate::plugin::Installed],
    ) {
        taken_out(services, installed, |id| self.ids.contains(id));
    }
}

/// Take each service `gone` answers true of, by id, out of the stack's `services` and of
/// its plugin's record in `installed`.
fn taken_out(
    services: &mut Vec<lemonfiber_manifest::Service>,
    installed: &mut [crate::plugin::Installed],
    gone: impl Fn(&str) -> bool,
) {
    services.retain(|service| !gone(&service.id));
    for one in installed {
        one.services.retain(|placed| !gone(&placed.service));
    }
}

/// Each service of its plugin the adapter `placed` writes: the one it fronts, and the
/// sibling it configures as that one's rehearsal.
fn written_through(placed: &crate::plugin::Placed) -> impl Iterator<Item = &str> {
    let rehearsal = placed.fields.rehearsal.as_ref();
    placed
        .fronts
        .as_deref()
        .into_iter()
        .chain(rehearsal.map(|sibling| sibling.service.as_str()))
}

/// Each service the operator declared unmanaged among `manifest`'s and those the `installed`
/// plugins brought, by id, with each adapter that writes one.
pub(crate) fn unmanaged(
    ctx: &crate::app::Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[crate::plugin::Installed],
) -> BTreeSet<String> {
    LeftAlone::among(&manifest.services, installed, &ctx.settings.unmanaged).ids
}

/// [`unmanaged`] among the stack's services and what is installed here now: none where
/// either cannot be read.
pub(crate) fn unmanaged_here(ctx: &crate::app::Ctx) -> BTreeSet<String> {
    ctx.stack
        .checked_manifest(ctx.today())
        .ok()
        .zip(crate::app::plugins::read(ctx).ok())
        .map(|(manifest, register)| unmanaged(ctx, &manifest, register.installed()))
        .unwrap_or_default()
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
    taken_out(services, installed, |id| {
        waiting.iter().any(|one| one.service == id) || owing.iter().any(|one| one == id)
    });
}

/// What the outside watcher and the metrics targets are read over: the stack's services and
/// what is installed here with every service held back kept and every one the operator's
/// choices take out of its form left out, and who answers at which address among them all,
/// which only the watcher's monitors are pointed at.
#[derive(Debug, Clone)]
pub(crate) struct Watched {
    /// The stack's services, every one held back kept and every one passed over left out.
    pub(crate) services: Vec<lemonfiber_manifest::Service>,
    /// What is installed here, every service held back kept and every one passed over left
    /// out.
    pub(crate) installed: Vec<crate::plugin::Installed>,
    /// Who fills each ask among them all, read for each service's address alone.
    pub(crate) addressed: crate::wiring::Fillers,
}

/// What a pass acts on: the stack and what is installed here, each less what the operator
/// declared unmanaged and every service held back until it is given what it needs.
pub(super) struct ActedOn {
    /// The stack.
    pub(super) manifest: lemonfiber_manifest::Manifest,
    /// What is installed here.
    pub(super) installed: Vec<crate::plugin::Installed>,
    /// Who fills each ask among them, settled as it is with nothing declared unmanaged, so
    /// an ask an unmanaged service filled is left unfilled and falls to no other service.
    pub(super) fillers: crate::wiring::Fillers,
    /// The same with every service held back kept, which only the outside watcher and the
    /// metrics targets are read over, so a service that waits is watched and measured and
    /// is routed, shown, fronted and asked nowhere.
    pub(super) watched: Watched,
    /// A settled line for each service declared unmanaged.
    pub(super) observed: Vec<crate::seed::Wiring>,
}

/// What a pass acts on of `manifest` and what `register` records as installed, with the
/// stack's project at `project`.
pub(super) fn acted_on(
    ctx: &crate::app::Ctx,
    manifest: lemonfiber_manifest::Manifest,
    register: &crate::plugin::Register,
    project: Option<&Path>,
) -> ActedOn {
    let mut installed = register.installed().to_vec();
    let alone = LeftAlone::among(&manifest.services, &installed, &ctx.settings.unmanaged);
    let (mut offering, mut offered_installed) = offered(ctx, &manifest, &installed);
    let addressed = filled(ctx, &manifest, &installed, project).leaving(alone.ids.clone());
    let fillers = filled(ctx, &offering, &offered_installed, project).leaving(alone.ids.clone());
    let mut services = manifest.services;
    alone.out_of(&mut services, &mut installed);
    alone.out_of(&mut offering.services, &mut offered_installed);
    taken_out(&mut services, &mut installed, |id| {
        addressed
            .service(id)
            .is_some_and(|one| addressed.passed_over(one))
    });
    ActedOn {
        manifest: offering,
        installed: offered_installed,
        fillers,
        watched: Watched {
            services,
            installed,
            addressed,
        },
        observed: alone.observed,
    }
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
    project: Option<&Path>,
) -> crate::wiring::Fillers {
    let fillers = crate::wiring::Fillers::of(
        manifest,
        installed,
        &crate::app::targets::chosen_fillers(ctx),
        project,
    )
    .numbered(crate::app::targets::ordinals(ctx));
    crate::app::targets::connected::standing_in(ctx, fillers)
}

/// The stack's manifest as it reads now.
///
/// # Errors
///
/// Where the stack cannot be read.
pub(crate) fn declared(
    ctx: &crate::app::Ctx,
) -> Result<lemonfiber_manifest::Manifest, Box<crate::error::Problem>> {
    ctx.stack
        .checked_manifest(ctx.today())
        .map_err(|failure| Box::new(failure.problem()))
}

/// What a pass acts on, as the stack and the record of what is installed read now.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
fn read(ctx: &crate::app::Ctx) -> Result<ActedOn, Box<crate::error::Problem>> {
    over(ctx, &crate::app::plugins::read(ctx)?)
}

/// What a pass acts on, as the stack reads now, were `register` the record of what is
/// installed.
///
/// # Errors
///
/// Where the stack cannot be read.
fn over(
    ctx: &crate::app::Ctx,
    register: &crate::plugin::Register,
) -> Result<ActedOn, Box<crate::error::Problem>> {
    let manifest = declared(ctx)?;
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    Ok(acted_on(ctx, manifest, register, project.as_deref()))
}

/// [`watched`], were `register` the record of what is installed.
pub(crate) fn watched_over(
    ctx: &crate::app::Ctx,
    register: &crate::plugin::Register,
) -> Option<(Watched, crate::wiring::Fillers)> {
    over(ctx, register)
        .ok()
        .map(|acted| (acted.watched, acted.fillers))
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
    read(ctx).map(|acted| (acted.manifest.services, acted.installed, acted.fillers))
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
    read(ctx).map(|acted| (acted.watched, acted.fillers))
}

/// Who fills each ask as a seed pass settles it, less every service the operator keeps
/// unmanaged: nothing where the stack or the record of what is installed will not read,
/// since a pass acting outside a seed then cannot tell what it may act on.
pub(crate) fn settled_fillers(ctx: &crate::app::Ctx) -> Option<crate::wiring::Fillers> {
    read_managed(ctx).ok().map(|(_, _, fillers)| fillers)
}
