//! The pass service's entry: beside whatever guards the household's streams, on the network
//! the two share, running the image this release pins.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::{UserMode, Value};
use lemonfiber_manifest::Manifest;

use super::entry::{literal, Unit};
use super::inputs::Inputs;
use super::profile_of;
use crate::plugin::Installed;
use crate::topology::Topology;

/// Nothing in the environment of the pass service, which reads only its own files.
static UNSET: BTreeMap<String, Value> = BTreeMap::new();

/// The pass service, running `image` with the guard's profile at its address on the
/// network it shares with the guard, where an image is pinned and a guard is filled.
pub(super) fn pass_unit<'a>(
    manifest: &Manifest,
    installed: &[Installed],
    inputs: &Inputs,
    topology: &Topology,
    image: Option<&str>,
) -> Option<Unit<'a>> {
    let image = image.filter(|_| inputs.pass)?;
    let at = topology.pass()?;
    let profile = profile_of(manifest, installed, inputs.guard.as_deref()?)?;
    Some(Unit {
        id: crate::pass::SERVICE,
        profile,
        held: None,
        image: literal(image),
        published: Vec::new(),
        contract: None,
        exporter: None,
        library: crate::project::entry::Library::Apart,
        config_path: Some(crate::pass::CONFIGURATION),
        config_ro: true,
        mounts: &[],
        pictures: None,
        shares: None,
        rehearses: None,
        tmpfs: &[],
        env: &UNSET,
        user: UserMode::Uid,
        posture: lemonfiber_manifest::container::Posture::Confined,
        mem_limit_mib: Some(crate::pass::MEMORY_MIB),
        processes: crate::project::entry::PROCESSES,
        shape: None,
        secrets_file: None,
        command: crate::pass::command(at),
        checked: None,
        waits: Vec::new(),
        dns_search: &[],
        hostname: None,
        granted: &[],
        reaches_host: false,
        schedule: None,
        carried: None,
        awaits: None,
        last_rules: None,
    })
}
