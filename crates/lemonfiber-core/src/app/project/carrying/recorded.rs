//! Which volumes nobody named a container had when it was taken away, kept beside
//! lemonfiber's settings, where no service writes: afterwards only this says whose they are.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::ports::docker::Nameless;

/// What the record is called.
const FILE: &str = "nameless-volumes.json";

/// One volume nobody named, and whose it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Had {
    /// The service whose container had it.
    pub(super) service: String,
    /// The path inside the container it was mounted at.
    pub(super) at: String,
    /// The volume, by the engine's name.
    pub(super) volume: String,
    /// When it was written down.
    pub(super) since: Instant,
}

/// Every volume on record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Recorded(Vec<Had>);

impl Recorded {
    /// The record of this machine, less each entry that names no volume the engine named or no
    /// path a service mounts at.
    ///
    /// # Errors
    ///
    /// Where it is there and cannot be read.
    pub(super) fn read(ctx: &Ctx) -> Result<Self, Box<Problem>> {
        let at = crate::app::targets::beside_env(ctx, FILE);
        let Self(mut held) = crate::app::record::read(at.as_deref())?;
        held.retain(|one| {
            Nameless::is_given(&one.volume)
                && lemonfiber_manifest::container::is_target(&one.at, false)
        });
        Ok(Self(held))
    }

    /// The volume `service` had at `at` last.
    pub(super) fn of(&self, service: &str, at: &str) -> Option<&Had> {
        self.0
            .iter()
            .find(|one| one.service == service && one.at == at)
    }

    /// Write down that the container of `service` has each of `volumes`, in place of what it
    /// had at the same paths before.
    ///
    /// # Errors
    ///
    /// Where the record cannot be written.
    pub(super) fn having(
        &mut self,
        ctx: &Ctx,
        service: &str,
        volumes: &[Nameless],
    ) -> Result<(), Box<Problem>> {
        let since = ctx.stamp();
        let had = |one: &Nameless| Had {
            service: service.to_owned(),
            at: said(&one.at),
            volume: one.volume.clone(),
            since,
        };
        let now: Vec<Had> = volumes.iter().map(had).collect();
        let known = |one: &Had| {
            self.of(&one.service, &one.at)
                .is_some_and(|held| held.volume == one.volume)
        };
        if now.iter().all(known) {
            return Ok(());
        }
        self.0.retain(|held| {
            !now.iter()
                .any(|one| one.service == held.service && one.at == held.at)
        });
        self.0.extend(now);
        self.kept(ctx)
    }

    /// Forget the volume `service` had at `at`.
    ///
    /// # Errors
    ///
    /// Where the record cannot be written.
    pub(super) fn done(&mut self, ctx: &Ctx, service: &str, at: &str) -> Result<(), Box<Problem>> {
        if self.of(service, at).is_none() {
            return Ok(());
        }
        self.0.retain(|one| one.service != service || one.at != at);
        self.kept(ctx)
    }

    /// Write the record.
    fn kept(&self, ctx: &Ctx) -> Result<(), Box<Problem>> {
        crate::app::record::keep(crate::app::targets::beside_env(ctx, FILE).as_deref(), self)
    }
}

/// `at`, a path inside a container, as a manifest writes it.
pub(super) fn said(at: &Path) -> String {
    let said = at.display().to_string();
    let plain = said.trim_end_matches('/');
    if plain.is_empty() {
        said
    } else {
        plain.to_owned()
    }
}
