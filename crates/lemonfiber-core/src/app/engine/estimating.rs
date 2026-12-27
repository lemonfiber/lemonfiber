//! What a plan runs once the plugins installed here, and those a start would install first,
//! are counted beside the stack's own services: each service behind a fence, and the memory
//! the whole of it is estimated to need.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::plugin::{Installed, Placed};
use crate::stack::closure::{declaring, Footprint, Plan};

/// Every plugin installed here with each of `coming` in place of any version of it.
pub(super) fn beside(ctx: &Ctx, coming: &[Installed]) -> Vec<Installed> {
    crate::app::plugins::read(ctx)
        .unwrap_or_default()
        .installed()
        .iter()
        .filter(|one| !coming.iter().any(|part| part.plugin == one.plugin))
        .chain(coming)
        .cloned()
        .collect()
}

/// `plan` with its memory estimated over everything it runs once `coming` is installed.
pub(super) fn counting(ctx: &Ctx, plan: Plan, coming: &[Installed]) -> Plan {
    let footprint =
        ctx.stack
            .checked_manifest(ctx.today())
            .map_or(plan.footprint.clone(), |manifest| {
                Running::of(ctx, &manifest, (&beside(ctx, coming), coming), &plan).estimated(ctx)
            });
    Plan { footprint, ..plan }
}

/// What a plan runs of a stack and the plugins installed beside it.
pub(super) struct Running<'a> {
    /// The stack.
    manifest: &'a Manifest,
    /// The plugins.
    installed: &'a [Installed],
    /// The stack's own services the plan holds.
    services: &'a [String],
    /// Each profile the plan activates, and that of each service one of its own runs inside.
    profiles: BTreeSet<String>,
    /// Each service another stands in place of.
    replaced: Vec<String>,
}

impl<'a> Running<'a> {
    /// What `plan` runs of `manifest` with `installed` installed, as this machine wires them,
    /// the profile of each of `coming` among what it activates, since a start installs them
    /// for it.
    pub(super) fn of(
        ctx: &Ctx,
        manifest: &'a Manifest,
        (installed, coming): (&'a [Installed], &[Installed]),
        plan: &'a Plan,
    ) -> Self {
        let topology = crate::app::project::placed_on(ctx, manifest, installed);
        let mut profiles = plan.profiles.clone();
        profiles.extend(coming.iter().map(crate::plugin::profile_of));
        profiles.extend(crate::project::hosting(
            manifest,
            installed,
            &topology,
            &plan.services,
        ));
        Self {
            manifest,
            installed,
            services: &plan.services,
            profiles,
            replaced: crate::wiring::replaced(
                manifest,
                installed,
                &crate::app::targets::chosen_fillers(ctx),
            ),
        }
    }

    /// Whether the plan starts `service`: one in a profile it activates that nothing stands
    /// in place of.
    fn starts(&self, service: &str) -> bool {
        !self.replaced.iter().any(|one| one == service)
            && crate::project::profile_of(self.manifest, self.installed, service)
                .is_some_and(|profile| self.profiles.contains(&profile))
    }

    /// Each service it runs behind a fence.
    pub(super) fn behind_fences(&self, ctx: &Ctx) -> Vec<String> {
        crate::app::project::guarded(ctx, self.manifest, self.installed)
            .fenced
            .into_iter()
            .filter(|service| self.starts(service))
            .collect()
    }

    /// The memory it is estimated to need: what each of the stack's services declares, what
    /// each service only a plugin brings declares, and what the fence of each behind one
    /// holds at rest, with each service declaring nothing named.
    pub(super) fn estimated(&self, ctx: &Ctx) -> Footprint {
        let brought: Vec<&Placed> = self
            .installed
            .iter()
            .flat_map(|one| &one.services)
            .filter(|placed| {
                !self
                    .manifest
                    .services
                    .iter()
                    .any(|one| one.id == placed.service)
                    && self.starts(&placed.service)
            })
            .collect();
        let fences = self.behind_fences(ctx);
        Footprint::of(
            declaring(self.manifest, self.services)
                .chain(
                    brought
                        .iter()
                        .map(|placed| (placed.service.as_str(), placed.memory_mib)),
                )
                .chain(
                    fences
                        .iter()
                        .map(|service| (service.as_str(), Some(crate::fence::AT_REST_MIB))),
                ),
        )
    }
}
