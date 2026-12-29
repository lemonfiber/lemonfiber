//! Which services have run on this machine, so a directory one of them keeps its files in
//! that is not there is a failure to find it and never nothing to copy.

use std::collections::{BTreeMap, BTreeSet};

use crate::app::project;
use crate::app::Ctx;
use crate::backup::Ran;
use crate::project::document;
use crate::project::entry::CONFIGURATION_TREE;

/// Every service of `known` the engine holds a container of, and every one the stack's
/// last start ran that its project gives a configuration directory of its own, each by name
/// with what says it has run; nothing where the engine did not say what it holds.
pub(super) async fn started(ctx: &Ctx, known: &BTreeSet<String>) -> Option<BTreeMap<String, Ran>> {
    let held = ctx.seams.engine.list(&ctx.settings.project).await.ok()?;
    let recorded = recorded(ctx);
    let mut services: BTreeMap<String, Ran> = recorded
        .iter()
        .map(|service| (service.clone(), Ran::Recorded))
        .collect();
    for container in held {
        if known.contains(&container.service) {
            let recorded = recorded.contains(&container.service);
            let id = container.id;
            services.insert(container.service, Ran::Contained { id, recorded });
        }
    }
    Some(services)
}

/// Every service the stack's last start ran that keeps a container and mounts its own
/// configuration directory, as the project and the profiles beside it say.
pub(crate) fn recorded(ctx: &Ctx) -> Vec<String> {
    let profiles = project::last_profiles(ctx);
    let Some(text) = project::held(ctx).filter(|_| !profiles.is_empty()) else {
        return Vec::new();
    };
    let unkept = document::unkept(&text);
    let mounted = document::sources(&text);
    document::active(&text, &profiles)
        .into_iter()
        .filter(|service| {
            let own = format!("./{CONFIGURATION_TREE}/{service}");
            !unkept.contains(service)
                && mounted
                    .iter()
                    .any(|(into, from)| into == service && *from == own)
        })
        .collect()
}
