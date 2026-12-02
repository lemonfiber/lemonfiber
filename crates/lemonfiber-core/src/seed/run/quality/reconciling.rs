//! Reconciling each curator a quality sync holds to what the catalogue gives its preset,
//! on the operator's word: the diff made from the curator's answer and the catalogue's,
//! recorded in the journal before anything is written, the preset handed to the sync and,
//! only while pruning is on, each format the preset does not name removed from the curator.
//!
//! And a release's score explained from the curator's own answers.

use lemonfiber_contract::capabilities::quality::sync;

use super::proving::{
    held_to, keyless, previewed, read_kept, read_one, unasked, unmasked, unproved, written,
};
use super::{holding, keyed, syncer, Ctx};
use crate::journal::{Change, Kind};
use crate::model::{QualitySync, ScoreExplained, ScoreStanding, SyncApplied};
use crate::ports::media::Kind as MediaKind;
use crate::ports::service::{Applied, CustomFormats, Profiled, Scored, Syncing};
use crate::quality::sync::Kept;
use crate::quality::Selection;
use crate::seed::State;
use crate::wiring::{Filler, Fillers};

/// Why an apply with nowhere to journal its diff wrote nothing.
const NOWHERE: &str = "there is nowhere to journal the diff, so nothing was written";

/// Every curator a quality sync holds to `selection`, reconciled: each read on its own, so
/// one that does not answer, refuses its key or whose catalogue cannot be read is reported
/// and left untouched while the others go on. A rehearsal answers each diff and writes
/// nothing to the stack. Where the secrets the answers are masked against cannot be read,
/// nothing is asked or written.
pub(crate) async fn reconciled(
    ctx: &Ctx,
    fillers: &Fillers,
    selection: &Selection,
) -> Vec<QualitySync> {
    let secrets = match super::masked::held(ctx) {
        Ok(secrets) => secrets,
        Err(why) => return unmasked(ctx, fillers, &why),
    };
    let mut found = Vec::new();
    for holding in holding(fillers) {
        let Some(syncer) = syncer(ctx, fillers, holding.asker).await else {
            found.extend(unasked(ctx, &holding));
            continue;
        };
        let adapter = sync::Adapter(syncer.adapter().clone());
        let (mut ours, mut restart) = (Vec::new(), false);
        for (curator, which, at) in &holding.curators {
            let media_type = which.media_type().to_owned();
            let Some(asked) = keyed(ctx, curator, *which, at, selection) else {
                ours.push(keyless(ctx, curator, media_type));
                continue;
            };
            let mut masking = secrets.clone();
            masking.push(asked.api_key.clone());
            let catalogued = adapter.intended(&asked).await;
            let (held, intended) = match read_one(ctx, fillers, curator, catalogued, &masking).await
            {
                Ok(read) => read,
                Err((standing, why)) => {
                    ours.push(unproved(curator, media_type, standing, why, ctx));
                    continue;
                }
            };
            let mine = read_kept(ctx).get(&curator.id).copied().unwrap_or_default();
            let account = held_to(ctx, curator, media_type.clone(), &held, &intended, mine);
            let asking = Asking {
                ctx,
                fillers,
                adapter: &adapter,
                curator,
                profiled: &asked,
                masking: &masking,
            };
            let (applied, took) = asking.reconcile(&account, &held).await;
            restart |= took == Some(Applied::OnRestart);
            let now = Some(ctx.seconds());
            let kept = match (&applied, took) {
                (_, Some(_)) => Kept {
                    written: now,
                    ..mine
                },
                (SyncApplied::Rehearsed, None) => Kept {
                    previewed: now,
                    ..mine
                },
                _ => mine,
            };
            ours.push(QualitySync {
                applied: Some(applied),
                ..held_to(ctx, curator, media_type, &held, &intended, kept)
            });
        }
        if restart {
            if let State::Failed { detail } = syncer.taken_up(ctx, Ok(Applied::OnRestart)).await {
                for one in &mut ours {
                    if one.applied == Some(SyncApplied::Written) {
                        one.applied = Some(SyncApplied::Refused {
                            why: super::masked::said(&detail, &secrets),
                        });
                    }
                }
            }
        }
        found.extend(ours);
    }
    found
}

/// One curator being reconciled through one sync.
struct Asking<'a> {
    /// The run asking.
    ctx: &'a Ctx,
    /// Every filler, the curator among them.
    fillers: &'a Fillers,
    /// The sync, over `quality.sync`.
    adapter: &'a sync::Adapter,
    /// The curator.
    curator: &'a Filler,
    /// The curator as the sync is asked about it.
    profiled: &'a Profiled,
    /// Every secret the sync's and the curator's words are masked against.
    masking: &'a [String],
}

impl Asking<'_> {
    /// What reconciling the curator `account` describes came to, and how the sync takes
    /// the preset up where it was handed it.
    async fn reconcile(
        &self,
        account: &QualitySync,
        held: &Scored,
    ) -> (SyncApplied, Option<Applied>) {
        match self.adapter.edited(self.profiled).await {
            Ok(Some(edit)) => {
                return (
                    match super::masked::named(&edit.path, self.masking) {
                        Ok(path) => SyncApplied::Kept { path },
                        Err(why) => SyncApplied::Refused { why },
                    },
                    None,
                )
            }
            Ok(None) => {}
            Err(failure) => return (self.refused("the quality sync", &failure), None),
        }
        let applied = match self.adapter.applied(self.profiled.which).await {
            Ok(applied) => applied,
            Err(failure) => return (self.refused("the quality sync", &failure), None),
        };
        if account.diff.is_empty() && applied == Some(self.profiled.preset) {
            return (SyncApplied::Unchanged, None);
        }
        if self.ctx.dry_run {
            previewed(self.ctx, &self.curator.id).await;
            return (SyncApplied::Rehearsed, None);
        }
        if let Err(why) = self.journalled(account) {
            return (SyncApplied::Refused { why }, None);
        }
        let took = match self.adapter.apply(self.profiled).await {
            Ok(took) => took,
            Err(failure) => return (self.refused("the quality sync", &failure), None),
        };
        written(self.ctx, &self.curator.id).await;
        match self.pruned(&account.diff.formats_removed, held).await {
            Ok(()) => (SyncApplied::Written, Some(took)),
            Err(why) => (SyncApplied::Refused { why }, Some(took)),
        }
    }

    /// The diff written down before anything is applied: an apply nothing records is not
    /// made.
    fn journalled(&self, account: &QualitySync) -> Result<(), String> {
        let paths = crate::app::targets::layout(self.ctx).ok_or_else(|| NOWHERE.to_owned())?;
        let change = Change {
            at: self.ctx.stamp(),
            operation: crate::quality::OPERATION.to_owned(),
            target: self.curator.name.clone(),
            kind: Kind::QualitySynced {
                curator: self.curator.name.clone(),
                diff: account.diff.clone(),
            },
        };
        crate::app::recover::journalled(&paths.journal(), &[change]).map_err(|failure| {
            format!("the diff could not be journalled, so nothing was written: {failure}")
        })
    }

    /// Each custom format named in `removed` taken off the curator by the id it holds it
    /// under, or why one was not.
    async fn pruned(&self, removed: &[String], held: &Scored) -> Result<(), String> {
        if removed.is_empty() {
            return Ok(());
        }
        let Some(curate) =
            super::super::curating::curated(self.ctx, self.fillers, self.curator).await
        else {
            return Err(format!(
                "the preset was written, and {} cannot be asked to remove a custom format",
                self.curator.name
            ));
        };
        for format in held
            .formats
            .iter()
            .filter(|format| removed.contains(&format.name))
        {
            if let Err(failure) = curate.remove_custom_format(format.id).await {
                return Err(format!(
                    "the preset was written, and removing the custom format {} failed: {}",
                    format.name,
                    super::masked::said(&failure.to_string(), self.masking)
                ));
            }
        }
        Ok(())
    }

    /// Nothing written, because `who` did not answer as `failure` says.
    fn refused(&self, who: &str, failure: &crate::ports::service::Failure) -> SyncApplied {
        SyncApplied::Refused {
            why: format!(
                "{who} did not answer: {}",
                super::masked::said(&failure.to_string(), self.masking)
            ),
        }
    }
}

/// `release` explained as the curator filing `kind` scores it, from what it matches the
/// release against and the scores it holds. Where the secrets its words are masked
/// against cannot be read, nothing is asked.
pub(crate) async fn explained(
    ctx: &Ctx,
    fillers: Option<&Fillers>,
    kind: MediaKind,
    release: String,
) -> ScoreExplained {
    let asked = ScoreExplained {
        release,
        media_type: kind.media_type().to_owned(),
        curator: None,
        profile: None,
        formats: Vec::new(),
        total: 0,
        minimum: None,
        cutoff: None,
        standing: ScoreStanding::Unknown,
        why: None,
    };
    let unknown = |asked: ScoreExplained, why: String| ScoreExplained {
        why: Some(why),
        ..asked
    };
    let secrets = match super::masked::held(ctx) {
        Ok(secrets) => secrets,
        Err(why) => {
            return unknown(
                asked,
                format!("nothing the curator answers can be shown: {why}"),
            )
        }
    };
    let Some(curator) = fillers.and_then(|fillers| {
        super::super::curators(fillers).into_iter().find(|curator| {
            curator
                .media_types()
                .iter()
                .any(|media_type| media_type == kind.media_type())
        })
    }) else {
        let why = format!("no curator files {}", kind.media_type());
        return unknown(asked, why);
    };
    let asked = ScoreExplained {
        curator: Some(curator.name().to_owned()),
        ..asked
    };
    let Some(curate) = curator.client(ctx).await else {
        let why = format!("{} cannot be asked yet", curator.name());
        return unknown(asked, why);
    };
    let said = |failure: crate::ports::service::Failure| match failure {
        crate::ports::service::Failure::Unsupported { .. } => format!(
            "{}'s adapter does not read its custom formats",
            curator.name()
        ),
        failure => format!(
            "{} did not answer: {}",
            curator.name(),
            super::masked::said(&failure.to_string(), &secrets)
        ),
    };
    let held = match curate.custom_formats().await {
        Ok(held) => held,
        Err(failure) => return unknown(asked, said(failure)),
    };
    match curate.matched(&asked.release).await {
        Ok(matched) => crate::quality::sync::explain(&held, &matched, asked),
        Err(failure) => unknown(asked, said(failure)),
    }
}

#[cfg(test)]
mod tests;
