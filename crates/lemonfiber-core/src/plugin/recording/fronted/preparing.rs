//! What the containers of a recording are given before any starts: the throwaway copies of
//! their starting files, the rehearsal sibling's included, the adapter's key and its
//! upstream's credentials, each secret one value wherever it is written.

use std::collections::BTreeMap;
use std::path::Path;

use lemonfiber_contract::adapter::KEY_FILE;

use super::super::asked::Service;
use super::super::joined::{Copies, Sibling, JOINED};
use super::super::left;
use super::super::minted::{environment, known, valued, Minting};
use super::super::served::{ENVIRONMENT, RECORDED};
use super::super::stood_in::{StandIns, STAND_INS};
use super::serving::owned_by;
use super::{refused, Faulted, Fronting, Placed, Recorder, Starting, Throwaway};
use crate::ports::serving::Serve;

/// What both containers and each joined sibling are given before any starts.
pub(super) struct Prepared<'a> {
    /// The throwaway copy of the upstream's starting files.
    pub(super) copy: Throwaway,
    /// Its throwaway library, where it takes one.
    pub(super) data: Option<std::path::PathBuf>,
    /// The throwaway copy of the adapter's starting files, which holds its key, where it
    /// is not its own upstream and so has a copy apart from [`Self::copy`].
    apart: Option<Throwaway>,
    /// The throwaway copy of the starting files of the adapter's rehearsal sibling, holding
    /// what the upstream's copy holds, where the adapter names one apart from its upstream.
    pub(super) rehearsal: Option<Throwaway>,
    /// The key lemonfiber minted for the adapter.
    pub(super) key: String,
    /// Every credential minted for the run so far, which every answer is scrubbed of.
    pub(super) made: Vec<String>,
    /// Each variable that reads a setting or a secret, by the container it is given to.
    pub(super) given: Given,
    /// Where the upstream's container holds the throwaway internal certificate, and its
    /// SHA-256, where the adapter speaks the contract that hands it one.
    pub(super) certificate: Option<(String, String)>,
    /// The throwaway copy of each joined sibling's starting files.
    _siblings: Copies<'a>,
    /// Each joined sibling's container, its secrets the values every other container of
    /// the run is given.
    pub(super) siblings: Vec<(Sibling<'a>, Serve)>,
}

/// Each variable reading a setting or a secret, as `NAME=value`, by the container it is
/// given to.
pub(super) struct Given {
    /// The upstream's.
    pub(super) upstream: Vec<String>,
    /// The adapter's, where it runs apart from its upstream.
    pub(super) adapter: Vec<String>,
    /// The rehearsal sibling's, where the adapter names one.
    pub(super) rehearsal: Vec<String>,
}

impl Given {
    /// What each of the three reads: its settings from `stand_ins`, and its secrets the
    /// values `secrets` holds for them or ones minted now, kept there and in `made`.
    fn of(
        minting: &Minting<'_>,
        stand_ins: &mut StandIns,
        secrets: &mut BTreeMap<String, String>,
        made: &mut Vec<String>,
        upstream: &Placed,
        adapter: Fronting<'_>,
    ) -> Result<Self, Faulted> {
        let mut read = |placed: Option<&Placed>| -> Result<Vec<String>, Faulted> {
            let Some(placed) = placed else {
                return Ok(Vec::new());
            };
            let mut env = stand_ins
                .settings(placed, minting.random)
                .map_err(refused(STAND_INS))?;
            let secreted =
                environment(minting, secrets, placed, made).map_err(refused(ENVIRONMENT))?;
            env.extend(secreted);
            Ok(env)
        };
        let apart = adapter.placed.service != upstream.service;
        Ok(Self {
            upstream: read(Some(upstream))?,
            adapter: read(apart.then_some(adapter.placed))?,
            rehearsal: read(adapter.rehearsal.map(|(_, sibling)| sibling))?,
        })
    }
}

/// Each secret any copy's files name, with the value written for it, then each stand-in
/// nothing wrote.
fn written(
    copy: &Throwaway,
    held: Option<&Throwaway>,
    siblings: &Copies<'_>,
    stand_ins: &StandIns,
) -> BTreeMap<String, String> {
    known(
        held.into_iter()
            .flat_map(Throwaway::written)
            .chain(siblings.written())
            .chain(copy.written()),
        stand_ins,
    )
}

/// Each field of the adapter's `upstream` whose secret holds a value for the run, holding
/// the value its upstream was given.
fn handed(
    minting: &Minting<'_>,
    secrets: &mut BTreeMap<String, String>,
    adapter: &Placed,
    made: &mut Vec<String>,
) -> Result<Vec<(String, String)>, String> {
    let mut handed = Vec::new();
    for (field, secret) in &adapter.upstream {
        if let Some(held) = valued(minting, secrets, secret, made)? {
            handed.push((field.clone(), held));
        }
    }
    Ok(handed)
}

/// The adapter's own copy of its starting files, where it is not its own upstream, laid
/// with the files it is recorded over and mountable.
fn adapting(
    recorder: Recorder<'_>,
    root: &Path,
    adapter: Fronting<'_>,
) -> Result<Throwaway, Faulted> {
    let apart = Throwaway::recording(
        Starting {
            root,
            service: &adapter.placed.service,
        },
        &adapter.service.recorded_replacements,
        recorder.random,
    )
    .map_err(refused("adapter's starting files"))?;
    apart
        .recorded(root, &adapter.service.recorded_files)
        .map_err(refused(RECORDED))?;
    super::super::settled::mountable(adapter.placed, &apart)
        .map_err(refused("adapter's mounts"))?;
    Ok(apart)
}

/// The rehearsal's copy of its starting files, beside the upstream's, where the adapter
/// runs apart and names a rehearsal.
fn rehearsing(
    recorder: Recorder<'_>,
    root: &Path,
    adapter: Fronting<'_>,
    apart: bool,
    copy: &Throwaway,
) -> Result<Option<Throwaway>, Faulted> {
    adapter
        .rehearsal
        .filter(|_| apart)
        .map(|(declared, sibling)| {
            Throwaway::alongside(
                Starting {
                    root,
                    service: &sibling.service,
                },
                &declared.recorded_replacements,
                recorder.random,
                copy,
            )
            .and_then(|rehearsing| {
                rehearsing
                    .recorded(root, &declared.recorded_files)
                    .and_then(|()| super::super::settled::mountable(sibling, &rehearsing))
                    .map(|()| rehearsing)
            })
        })
        .transpose()
        .map_err(refused("rehearsal's starting files"))
}

impl<'a> Prepared<'a> {
    /// The copy that holds the adapter's key: its own, or its upstream's where it is its
    /// own upstream.
    pub(super) fn held(&self) -> &Throwaway {
        self.apart.as_ref().unwrap_or(&self.copy)
    }

    /// Both copies, each joined sibling's and the adapter's key, or why one could not be
    /// made.
    pub(super) fn of(
        recorder: Recorder<'_>,
        root: &Path,
        service: Service<'a>,
        adapter: Fronting<'_>,
    ) -> Result<Self, Faulted> {
        let (manifested, upstream) = (service.declared, service.placed);
        let (declared, siblings) = (service.secrets, service.siblings);
        let mut stand_ins = StandIns::of(declared, recorder.random).map_err(refused(STAND_INS))?;
        let copy = Throwaway::recording(
            Starting {
                root,
                service: &upstream.service,
            },
            &manifested.recorded_replacements,
            recorder.random,
        )
        .map_err(refused("starting files"))?;
        copy.recorded(root, &manifested.recorded_files)
            .map_err(refused(RECORDED))?;
        left::scheduled(root, upstream).map_err(refused(left::LEFT))?;
        if upstream.fields.schedule.is_some() && adapter.placed.service != upstream.service {
            let left = left::read(root, &upstream.service).map_err(refused(left::LEFT))?;
            copy.laid(&left).map_err(refused(left::LEFT))?;
        }
        let data = super::super::settled::library(upstream, &copy).map_err(refused("data"))?;
        let fingerprint = crate::plugin::program::certified(upstream, &copy, recorder.confined)
            .map_err(refused("certificate"))?;
        super::super::settled::mountable(upstream, &copy)
            .map_err(refused(super::super::settled::MOUNTS))?;
        let internal =
            super::super::settled::internal(upstream, adapter.placed, &copy, recorder.confined)
                .map_err(refused("internal certificate"))?;
        let apart = (adapter.placed.service != upstream.service)
            .then(|| adapting(recorder, root, adapter))
            .transpose()?;
        let rehearsal = rehearsing(recorder, root, adapter, apart.is_some(), &copy)?;
        let joined = Copies::of(siblings, root, recorder.random).map_err(refused(JOINED))?;
        let held = apart.as_ref().unwrap_or(&copy);
        let key = crate::secret::generate(recorder.random).ok_or_else(|| {
            refused("adapter's key")(crate::secret::NO_RANDOMNESS_FOR_PASSWORD.to_owned())
        })?;
        held.hold(KEY_FILE, &key)
            .map_err(refused("adapter's key"))?;
        let mut made: Vec<String> = std::iter::once(key.clone())
            .chain(copy.made().map(str::to_owned))
            .chain(apart.iter().flat_map(Throwaway::made).map(str::to_owned))
            .chain(
                rehearsal
                    .iter()
                    .flat_map(Throwaway::made)
                    .map(str::to_owned),
            )
            .chain(joined.made().map(str::to_owned))
            .chain(fingerprint)
            .chain(internal.as_ref().map(|(_, pinned)| pinned.clone()))
            .collect();
        let mut secrets = written(&copy, apart.as_ref(), &joined, &stand_ins);
        let minting = Minting::at(root, recorder.random, declared);
        let siblings = joined
            .serves(
                &minting,
                &mut secrets,
                &mut stand_ins,
                &owned_by(held),
                &mut made,
            )
            .map_err(refused(JOINED))?;
        let given = Given::of(
            &minting,
            &mut stand_ins,
            &mut secrets,
            &mut made,
            upstream,
            adapter,
        )?;
        made.extend(stand_ins.made.iter().cloned());
        let handed = handed(&minting, &mut secrets, adapter.placed, &mut made)
            .map_err(refused("adapter's upstream credentials"))?;
        if !handed.is_empty() {
            super::filling::handed_over(held, &handed)
                .map_err(refused("adapter's upstream credentials"))?;
        }
        Ok(Self {
            copy,
            data,
            apart,
            rehearsal,
            key,
            made,
            given,
            certificate: internal,
            _siblings: joined,
            siblings,
        })
    }
}

#[cfg(test)]
mod tests;
