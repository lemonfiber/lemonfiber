//! The line written in the place of a media server lemonfiber does not run: under that
//! server's service id and in its profile, with its configuration directory read-only and
//! nothing else of it. The server's own image is never written there.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::{Posture, UserMode, Value};

use super::entry::{literal, Library, Unit};
use super::Reading;
use crate::certificate::internal::INTERNAL;
use crate::line::Line;
use crate::topology::Topology;

/// The profile a media server lemonfiber does not run is held under where no line can stand in
/// its place: one no start activates, and no form or plugin can be named.
pub const UNLINED: &str = "lemonfiber.unlined";

/// The line the project writes, where it writes one.
pub(super) struct Lining<'a> {
    standing: Option<Standing<'a>>,
}

/// The line standing in one service's place.
struct Standing<'a> {
    service: &'a str,
    line: &'a Line,
    image: Option<&'a str>,
    handed: BTreeMap<String, Value>,
}

impl<'a> Lining<'a> {
    /// The line in the place of the one of `units` that `reading` says lemonfiber does not
    /// run.
    pub(super) fn of(units: &[Unit<'_>], reading: &Reading<'a>, topology: &Topology) -> Self {
        let standing = reading.line.and_then(|(service, line)| {
            let unit = units.iter().find(|unit| unit.id == service)?;
            let configuration = unit.config_path.unwrap_or_default().trim_end_matches('/');
            Some(Standing {
                service,
                line,
                image: reading.egress,
                handed: line.handed(
                    format!("{configuration}/{INTERNAL}"),
                    topology
                        .guard_on_media()
                        .filter(|_| reading.apart.is_none()),
                ),
            })
        });
        Self { standing }
    }

    /// `unit`, or the line in its place where it is the server's: held back under
    /// [`UNLINED`] where no image of the line is pinned.
    pub(super) fn lined<'u>(&'u self, unit: Unit<'u>) -> Unit<'u> {
        match &self.standing {
            Some(standing) if standing.service == unit.id => standing.in_place_of(unit),
            _ => unit,
        }
    }
}

impl Standing<'_> {
    fn in_place_of<'u>(&'u self, unit: Unit<'u>) -> Unit<'u> {
        Unit {
            held: self.image.map_or(Some(UNLINED), |_| unit.held),
            image: literal(self.image.unwrap_or_default()),
            published: Vec::new(),
            contract: None,
            exporter: None,
            library: Library::Apart,
            config_ro: true,
            mounts: &[],
            pictures: None,
            shares: None,
            rehearses: None,
            tmpfs: &[],
            env: &self.handed,
            user: UserMode::Uid,
            posture: Posture::Confined,
            mem_limit_mib: Some(crate::line::MEMORY_MIB),
            shape: None,
            secrets_file: None,
            command: Line::command(),
            checked: Some(Line::checked()),
            waits: Vec::new(),
            dns_search: &[],
            hostname: None,
            granted: &[],
            kernel: &crate::line::KERNEL,
            reaches_host: self.line.reaches_host(),
            schedule: None,
            carried: None,
            ..unit
        }
    }
}
