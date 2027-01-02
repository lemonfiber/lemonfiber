//! Which volumes nobody named a container had when it was taken away, kept beside
//! lemonfiber's settings, where no service writes: afterwards only this says whose they are.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::NAMELESS_VOLUMES as FILE;
use crate::error::Problem;
use crate::instant::Instant;
use crate::ports::docker::Nameless;

/// One volume nobody named, and whose it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Had {
    /// The service whose container had it.
    pub(super) service: String,
    /// The path inside the container it was mounted at.
    pub(super) at: String,
    /// The volume, by the engine's name.
    pub(super) volume: String,
    /// When a container of the service was last seen with it.
    pub(super) since: Instant,
    /// What the operator was told of it, where they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) told: Option<Told>,
}

/// That the operator was told that a volume held files that are not in what its service has in
/// its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Told {
    /// What the service had in its place.
    pub(super) to: String,
    /// When the volume was looked into.
    pub(super) looked: Instant,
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

    /// Each volume `service` had at `at`, the last one first.
    pub(super) fn at<'a>(&'a self, service: &'a str, at: &'a str) -> impl Iterator<Item = &'a Had> {
        self.0
            .iter()
            .rev()
            .filter(move |one| one.service == service && one.at == at)
    }

    /// Whether a service had `volume`.
    pub(super) fn has(&self, volume: &str) -> bool {
        self.0.iter().any(|one| one.volume == volume)
    }

    /// Each volume `service` had.
    pub(super) fn had(&self, service: &str) -> Vec<Nameless> {
        let had = self.0.iter().filter(|one| one.service == service);
        had.map(|one| Nameless {
            volume: one.volume.clone(),
            at: one.at.clone().into(),
        })
        .collect()
    }

    /// Each path `service` had a volume at.
    pub(super) fn paths(&self, service: &str) -> Vec<String> {
        let had = self.0.iter().filter(|one| one.service == service);
        let paths: std::collections::BTreeSet<String> = had.map(|one| one.at.clone()).collect();
        paths.into_iter().collect()
    }

    /// When a container of `service` was last seen with `volume`.
    pub(super) fn seen(&self, service: &str, volume: &str) -> Option<Instant> {
        let mut had = self.0.iter();
        had.find(|one| one.service == service && one.volume == volume)
            .map(|one| one.since)
    }

    /// Each volume a service had, whether or not the operator was told of it.
    pub(super) fn every(&self) -> impl Iterator<Item = &Had> {
        self.0.iter()
    }

    /// Write down that the container of `service` has each of `volumes` now, beside what it had
    /// before.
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
            told: None,
        };
        let before = self.0.clone();
        for held in self.0.iter_mut().filter(|one| one.service == service) {
            if volumes.iter().any(|one| one.volume == held.volume) {
                held.since = since;
            }
        }
        let now: Vec<Had> = volumes
            .iter()
            .map(had)
            .filter(|one| {
                !self
                    .at(service, &one.at)
                    .any(|held| held.volume == one.volume)
            })
            .collect();
        self.0.extend(now);
        if self.0 == before {
            return Ok(());
        }
        self.kept(ctx)
    }

    /// Whether the operator was told that the files of `volume` are not in `to`.
    pub(super) fn is_told(&self, volume: &str, to: &str) -> bool {
        let mut told = self.told();
        told.any(|(one, told)| one.volume == volume && told.to == to)
    }

    /// Each volume the operator was told of, with what they were told.
    pub(super) fn told(&self) -> impl Iterator<Item = (&Had, &Told)> {
        let told = self.0.iter();
        told.filter_map(|one| Some((one, one.told.as_ref()?)))
    }

    /// Write down that the operator is told that the files `service` had in `volume` are not in
    /// `to`.
    ///
    /// # Errors
    ///
    /// Where the record cannot be written.
    pub(super) fn telling(
        &mut self,
        ctx: &Ctx,
        (service, volume): (&str, &str),
        to: &str,
    ) -> Result<(), Box<Problem>> {
        let looked = ctx.stamp();
        for one in &mut self.0 {
            if one.service == service && one.volume == volume {
                one.told = Some(Told {
                    to: to.to_owned(),
                    looked,
                });
            }
        }
        self.kept(ctx)
    }

    /// Forget that `service` had `volume`.
    ///
    /// # Errors
    ///
    /// Where the record cannot be written.
    pub(super) fn done(
        &mut self,
        ctx: &Ctx,
        service: &str,
        volume: &str,
    ) -> Result<(), Box<Problem>> {
        let before = self.0.len();
        self.0
            .retain(|one| one.service != service || one.volume != volume);
        if self.0.len() == before {
            return Ok(());
        }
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
