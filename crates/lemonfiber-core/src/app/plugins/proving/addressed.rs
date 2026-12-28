//! What an action on a plugin's containers addresses.

use std::collections::BTreeSet;
use std::path::Path;

use crate::app::Ctx;
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// What an action on a plugin's containers addresses: its own services, the egress
/// written beside each declaring one and the fence beside each running behind one, under
/// its own profile and those of the services
/// they run inside.
pub(in crate::app::plugins) struct Addressed {
    /// Its services, then the egress written beside each declaring one, then the fence
    /// beside each running behind one.
    pub(super) services: Vec<String>,
    /// Its own profile and those of the services its services run inside.
    pub(super) profiles: BTreeSet<String>,
}

impl Addressed {
    /// What an action on `installed`'s containers addresses on this machine.
    pub(in crate::app::plugins) fn of(ctx: &Ctx, installed: &Installed) -> Self {
        let alongside = crate::app::project::alongside(ctx, installed);
        Self {
            services: installed
                .services
                .iter()
                .map(|placed| placed.service.clone())
                .chain(alongside.egresses)
                .chain(alongside.fences)
                .collect(),
            profiles: std::iter::once(crate::plugin::profile_of(installed))
                .chain(alongside.profiles)
                .collect(),
        }
    }

    /// What an action on `services` of the project on disk addresses, whoever's they are, under
    /// every profile that project has.
    fn named(ctx: &Ctx, services: &[String]) -> Self {
        let project = crate::app::project::held(ctx).unwrap_or_default();
        Self {
            services: services.to_vec(),
            profiles: crate::project::document::profiles(&project),
        }
    }

    /// What it addresses of the project on disk: each service of `installed`, and what is
    /// written beside them where that project declares it, since the engine refuses to take
    /// anything away where one it is named is not declared; everything where none is on disk.
    pub(super) fn standing(&self, ctx: &Ctx, installed: &Installed) -> Vec<String> {
        let declared =
            crate::app::project::held(ctx).map(|text| crate::project::document::declared(&text));
        self.services
            .iter()
            .filter(|service| {
                declared.as_ref().is_none_or(|all| all.contains(service))
                    || installed
                        .services
                        .iter()
                        .any(|placed| placed.service == **service)
            })
            .cloned()
            .collect()
    }

    /// What it addresses but each of `held` and the egress and the fence written beside each of
    /// them.
    pub(super) fn but(&self, held: &[String]) -> Vec<String> {
        let left_out: BTreeSet<String> = held
            .iter()
            .cloned()
            .chain(held.iter().map(|service| crate::egress::of(service)))
            .chain(held.iter().map(|service| crate::fence::of(service)))
            .collect();
        self.services
            .iter()
            .filter(|service| !left_out.contains(*service))
            .cloned()
            .collect()
    }
}

/// Carry `act` out on `services` of the project as it lies on the disk, which is not written.
/// While one version of a plugin takes the place of another the record names the one that
/// goes, so a project written from it would bring that one on again.
///
/// # Errors
///
/// Why not, where the engine did not.
pub(in crate::app::plugins) async fn as_it_lies(
    ctx: &Ctx,
    stack: &Path,
    services: &[String],
    act: fn(Vec<String>) -> Action,
) -> Result<(), String> {
    let action = act(services.to_vec());
    let command = super::invocation(ctx, &Addressed::named(ctx, services), stack, &action);
    match ctx.seams.runner.run(&command).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(format!(
            "the container engine did not {} {}: {}",
            action.name(),
            services.join(", "),
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    }
}

/// What an act on `installed` addresses, and what of it a start brings up but each of `held`
/// and what is written beside it.
pub(in crate::app::plugins) fn addressing(
    ctx: &Ctx,
    installed: &Installed,
    held: &[String],
) -> (Vec<String>, Vec<String>) {
    let addressed = Addressed::of(ctx, installed);
    let starting = addressed.but(held);
    (addressed.services, starting)
}
