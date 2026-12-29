//! What the engine answers a fence needs: its containers holding the rules a fence
//! installs, its host's addresses, and a subnet of its own for each network of the project.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;

use crate::fence::{expected, Answered};
use crate::ports::program::{Ran, Run, Unran};
use crate::project::Project;

/// The fence image the stack pins.
pub(crate) const IMAGE: &str = "ghcr.io/lemonfiber/fence:0.19.0@sha256:9e1d000000000000000000000000000000000000000000000000000000000000";

/// The addresses the engine's host answers with.
pub(crate) const HOST: [IpAddr; 1] = [IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))];

/// An engine whose containers hold a fence's rules, whose volume holds its waiting
/// program and whose host answers [`HOST`], every other run answered with `rest`.
pub(crate) fn ready(rest: Result<Ran, Unran>) -> Arc<Proving> {
    Proving::commanded(
        vec![
            (
                crate::app::project::FENCE_PROBED,
                Proving::exited(0, crate::fence::HOLDS),
            ),
            (
                crate::fence::PROGRAM,
                Proving::exited(0, crate::fence::HOLDS),
            ),
            (
                crate::app::project::FENCE_ASKED,
                Proving::exited(
                    0,
                    &HOST
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ),
        ],
        rest,
    )
}

/// An engine answering what a fence needs as [`ready`] does, and no other run.
pub(crate) fn alone() -> Arc<Proving> {
    ready(Err(Unran::Unreachable {
        reason: "no engine in a test".to_owned(),
    }))
}

/// Each of `runs` but those asking the engine what a fence needs.
pub(crate) fn unfencing(runs: Vec<Run>) -> Vec<Run> {
    let fencing = [
        crate::app::project::FENCE_PROBED,
        crate::app::project::FENCE_ASKED,
        crate::fence::PROGRAM,
    ];
    runs.into_iter()
        .filter(|run| {
            !run.args
                .first()
                .is_some_and(|first| fencing.contains(&first.as_str()))
        })
        .collect()
}

/// What `write` writes over the networks the engine answers for what it writes first.
pub(crate) fn settled(write: impl Fn(&BTreeMap<String, Answered>) -> Project) -> Project {
    write(&expected(&write(&BTreeMap::new()).topology))
}

/// [`kept_for`] with `installed` alone installed.
pub(crate) fn kept(
    ctx: &crate::app::Ctx,
    directory: &std::path::Path,
    installed: &crate::plugin::Installed,
) {
    kept_for(ctx, directory, std::slice::from_ref(installed));
}

/// Keep in `directory` what the engine answered for the project of `ctx`'s stack with
/// `installed` installed: that its containers hold a fence's rules, its host's addresses,
/// each network and what [`programmed`] keeps.
pub(crate) fn kept_for(
    ctx: &crate::app::Ctx,
    directory: &std::path::Path,
    installed: &[crate::plugin::Installed],
) {
    let topology = ctx
        .stack
        .manifest()
        .map(|manifest| {
            programmed(ctx, directory, &manifest, installed);
            crate::app::project::placed_on(ctx, &manifest, installed)
        })
        .unwrap_or_default();
    let networks: String = expected(&topology)
        .iter()
        .map(|(declared, network)| network.line(declared))
        .collect();
    let _ = std::fs::write(directory.join(crate::fence::NETWORKS_HELD), networks);
    let _ = std::fs::write(
        directory.join(crate::fence::NFTABLES_HELD),
        crate::fence::HOLDS,
    );
    let _ = std::fs::write(
        directory.join(crate::fence::HELD),
        crate::fence::addresses(&HOST),
    );
}

/// Keep in `directory` that the volume of the fence this build pins holds its waiting program,
/// and how each image starts that a service of `manifest` or `installed` runs inside another's
/// network, leading nothing mounted in it elsewhere.
pub(crate) fn programmed(
    ctx: &crate::app::Ctx,
    directory: &std::path::Path,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[crate::plugin::Installed],
) {
    let start = crate::ports::docker::Start {
        entrypoint: vec!["/init".to_owned()],
        command: Vec::new(),
    };
    let inside = crate::app::project::guarded(ctx, manifest, installed).inside;
    let starts: BTreeMap<&String, &crate::ports::docker::Start> =
        inside.keys().map(|image| (image, &start)).collect();
    let lying: BTreeMap<&String, crate::fence::Looked> = inside
        .iter()
        .map(|(image, paths)| {
            let looked =
                crate::fence::Looked::at(paths.clone(), crate::ports::docker::Lying::default());
            (image, looked)
        })
        .collect();
    let _ = std::fs::write(
        directory.join(crate::fence::PROGRAM_HELD),
        lemonfiber_bundled::FENCE.unwrap_or_default(),
    );
    let _ = std::fs::write(
        directory.join(crate::fence::STARTS_HELD),
        serde_json::to_string(&starts).unwrap_or_default(),
    );
    let _ = std::fs::write(
        directory.join(crate::fence::LYING_HELD),
        serde_json::to_string(&lying).unwrap_or_default(),
    );
}
