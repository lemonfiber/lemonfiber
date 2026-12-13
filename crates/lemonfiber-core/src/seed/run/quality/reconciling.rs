//! Reconciling each curator a quality sync holds to what the catalogue gives its preset,
//! on the operator's word: the diff made from the curator's answer and the catalogue's,
//! recorded in the journal before anything is written, the preset handed to the sync and,
//! only while pruning is on, each format the preset does not name removed from the curator.
//!
//! And a release's score explained from the curator's own answers.

use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::quality::sync;

use super::proving::{
    held_to, keyless, previewed, read_curator, read_kept, read_one, unasked, unmasked, unproved,
    waiting, written,
};
use super::{holding, keyed, syncer, Ctx};
use crate::journal::{Change, Kind};
use crate::model::{QualitySync, ScoreExplained, ScoreStanding, SyncApplied, SyncState};
use crate::ports::media::Kind as MediaKind;
use crate::ports::service::{
    Applied, Catalogued, CustomFormats, Failure, Intended, Profiled, Scored, Syncing,
};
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
            let unread = match &catalogued {
                Ok(Catalogued::Unreadable { why }) => Some(why.clone()),
                _ => None,
            };
            let read = match accounted(ctx, fillers, curator, &asked, catalogued, &masking).await {
                Ok(read) => read,
                Err((standing, why)) => {
                    let account = unproved(curator, media_type.clone(), standing, why, ctx);
                    let first = match unread {
                        Some(unread) => {
                            let asking = First {
                                ctx,
                                fillers,
                                adapter: &adapter,
                                curator,
                                profiled: &asked,
                                masking: &masking,
                            };
                            asking.in_run(account, media_type, &unread).await
                        }
                        None => (account, None),
                    };
                    restart |= first.1 == Some(Applied::OnRestart);
                    ours.push(first.0);
                    continue;
                }
            };
            let Read {
                account,
                held,
                intended,
                curate,
                mine,
            } = read;
            let asking = Asking {
                ctx,
                adapter: &adapter,
                curate: &curate,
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
    /// The sync, over `quality.sync`.
    adapter: &'a sync::Adapter,
    /// The curator, over `library.curate`.
    curate: &'a curate::Adapter,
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
        match self.write(account, held).await {
            Ok(took) => (SyncApplied::Written, Some(took)),
            Err((why, took)) => (SyncApplied::Refused { why }, took),
        }
    }

    /// The diff `account` holds journalled, the preset handed to the sync and each format
    /// the diff removes taken off the curator: how the sync takes the preset up, or why
    /// the write stopped and how the sync took it up where it was handed it.
    async fn write(
        &self,
        account: &QualitySync,
        held: &Scored,
    ) -> Result<Applied, (String, Option<Applied>)> {
        self.journalled(account).map_err(|why| (why, None))?;
        let took = match self.adapter.apply(self.profiled).await {
            Ok(took) => took,
            Err(failure) => return Err((said("the quality sync", &failure, self.masking), None)),
        };
        written(self.ctx, &self.curator.id).await;
        self.pruned(&account.diff.formats_removed, held)
            .await
            .map(|()| took)
            .map_err(|why| (why, Some(took)))
    }

    /// The diff written down before anything is applied: an apply nothing records is not
    /// made.
    fn journalled(&self, account: &QualitySync) -> Result<(), String> {
        journalled(
            self.ctx,
            self.curator,
            Kind::QualitySynced {
                curator: self.curator.name.clone(),
                diff: account.diff.clone(),
                unread: None,
            },
        )
    }

    /// Each custom format named in `removed` taken off the curator by the id it holds it
    /// under, or why one was not.
    async fn pruned(&self, removed: &[String], held: &Scored) -> Result<(), String> {
        for format in held
            .formats
            .iter()
            .filter(|format| removed.contains(&format.name))
        {
            if let Err(failure) = self.curate.remove_custom_format(format.id).await {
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
    fn refused(&self, who: &str, failure: &Failure) -> SyncApplied {
        SyncApplied::Refused {
            why: said(who, failure, self.masking),
        }
    }
}

/// `kind`, a write to the sync for `curator`, recorded in the journal before it is made:
/// a write nothing records is not made.
fn journalled(ctx: &Ctx, curator: &Filler, kind: Kind) -> Result<(), String> {
    let paths = crate::app::targets::layout(ctx).ok_or_else(|| NOWHERE.to_owned())?;
    let change = Change {
        at: ctx.stamp(),
        operation: crate::quality::OPERATION.to_owned(),
        target: curator.name.clone(),
        kind,
    };
    crate::app::recover::journalled(&paths.journal(), &[change]).map_err(|failure| {
        format!("the diff could not be journalled, so nothing was written: {failure}")
    })
}

/// That `who` did not answer, as `failure` says, masked against `masking`.
fn said(who: &str, failure: &Failure, masking: &[String]) -> String {
    format!(
        "{who} did not answer: {}",
        super::masked::said(&failure.to_string(), masking)
    )
}

/// A curator whose sync holds no preset for it yet, handed its first while the sync's
/// catalogue cannot be read.
struct First<'a> {
    /// The run asking.
    ctx: &'a Ctx,
    /// Every filler of the stack.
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

impl First<'_> {
    /// The preset handed once the curator answers, recorded first in the journal as
    /// handed with no diff since the catalogue could not be read as `unread` says: how the
    /// sync takes it up, or why nothing was handed.
    async fn handed(&self, unread: &str) -> Result<Applied, Stopped> {
        read_curator(self.ctx, self.fillers, self.curator, self.masking)
            .await
            .map_err(|(standing, why)| Stopped {
                standing: Some(standing),
                why,
                took: None,
            })?;
        let stopped = |why| Stopped {
            standing: None,
            why,
            took: None,
        };
        journalled(
            self.ctx,
            self.curator,
            Kind::QualitySynced {
                curator: self.curator.name.clone(),
                diff: crate::model::SyncDiff::default(),
                unread: Some(crate::journal::Unread {
                    preset: self.profiled.preset.label().to_owned(),
                    why: super::masked::said(unread, self.masking),
                }),
            },
        )
        .map_err(stopped)?;
        let took = self
            .adapter
            .apply(self.profiled)
            .await
            .map_err(|failure| stopped(said("the quality sync", &failure, self.masking)))?;
        written(self.ctx, &self.curator.id).await;
        Ok(took)
    }

    /// `account`, the curator filing `media_type` whose catalogue could not be read as
    /// `unread` says, handed its first preset in an operator's run where the sync holds
    /// none for it and no hand edit stands, rehearsed only on a rehearsal: its account and
    /// how the sync takes the preset up where it was handed it.
    async fn in_run(
        &self,
        account: QualitySync,
        media_type: String,
        unread: &str,
    ) -> (QualitySync, Option<Applied>) {
        let answered = |applied, account: QualitySync| QualitySync {
            applied: Some(applied),
            ..account
        };
        let refused = |failure: &Failure| SyncApplied::Refused {
            why: said("the quality sync", failure, self.masking),
        };
        match self.adapter.edited(self.profiled).await {
            Ok(None) => {}
            Ok(Some(edit)) => {
                let kept = match super::masked::named(&edit.path, self.masking) {
                    Ok(path) => SyncApplied::Kept { path },
                    Err(why) => SyncApplied::Refused { why },
                };
                return (answered(kept, account), None);
            }
            Err(failure) => return (answered(refused(&failure), account), None),
        }
        match self.adapter.applied(self.profiled.which).await {
            Ok(None) => {}
            Ok(Some(_)) => return (account, None),
            Err(failure) => return (answered(refused(&failure), account), None),
        }
        if self.ctx.dry_run {
            return (answered(SyncApplied::Rehearsed, account), None);
        }
        match self.handed(unread).await {
            Ok(took) => {
                let waits = waiting(self.curator, media_type, unread, self.masking, self.ctx);
                (answered(SyncApplied::Written, waits), Some(took))
            }
            Err(stopped) => (
                answered(SyncApplied::Refused { why: stopped.why }, account),
                None,
            ),
        }
    }
}

/// What holding a curator to the catalogue reads: where it stands, the curator's answer,
/// the catalogue's, the client the curator answered through and what was kept of it.
struct Read {
    /// Where holding the curator to the catalogue stands.
    account: QualitySync,
    /// The curator's answer.
    held: Scored,
    /// The catalogue's answer.
    intended: Intended,
    /// The client the curator answered through.
    curate: curate::Adapter,
    /// What lemonfiber kept of the curator.
    mine: Kept,
}

/// `curator` and the catalogue's answer `catalogued` for the preset `profiled` names,
/// and where holding one to the other stands, or where the sync stands without them and
/// why.
async fn accounted(
    ctx: &Ctx,
    fillers: &Fillers,
    curator: &Filler,
    profiled: &Profiled,
    catalogued: Result<Catalogued, Failure>,
    masking: &[String],
) -> Result<Read, (SyncState, String)> {
    let (held, intended, curate) = read_one(ctx, fillers, curator, catalogued, masking).await?;
    let mine = read_kept(ctx).get(&curator.id).copied().unwrap_or_default();
    let media_type = profiled.which.media_type().to_owned();
    let account = held_to(ctx, curator, media_type, &held, &intended, mine);
    Ok(Read {
        account,
        held,
        intended,
        curate,
        mine,
    })
}

/// Why a change of preset was not written, or not wholly.
pub(super) struct Stopped {
    /// Where the sync stands where the curator or the catalogue could not be read.
    pub(super) standing: Option<SyncState>,
    /// Why, masked.
    pub(super) why: String,
    /// How the sync takes the preset up, where it was handed it before the write stopped.
    pub(super) took: Option<Applied>,
}

/// Whether the sync is handed a curator's first preset or another in place of the one it
/// holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Handing {
    /// The sync holds no preset for the curator yet.
    First,
    /// The sync holds another preset for the curator.
    Change,
}

/// The preset `profiled` names written for `curator`, through the reads, the diff and the
/// journal an apply takes: nothing written where the curator or the catalogue cannot be
/// read, apart from a first hand-over, which once the curator answers is handed with no
/// diff while the catalogue cannot be read. How the sync takes it up, or why the write
/// stopped.
pub(super) async fn changed(
    ctx: &Ctx,
    fillers: &Fillers,
    adapter: &sync::Adapter,
    curator: &Filler,
    profiled: &Profiled,
    masking: &[String],
    handing: Handing,
) -> Result<Applied, Stopped> {
    let catalogued = adapter.intended(profiled).await;
    if let (Handing::First, Ok(Catalogued::Unreadable { why })) = (handing, &catalogued) {
        let first = First {
            ctx,
            fillers,
            adapter,
            curator,
            profiled,
            masking,
        };
        return first.handed(why).await;
    }
    let read = accounted(ctx, fillers, curator, profiled, catalogued, masking)
        .await
        .map_err(|(standing, why)| Stopped {
            standing: Some(standing),
            why,
            took: None,
        })?;
    let asking = Asking {
        ctx,
        adapter,
        curate: &read.curate,
        curator,
        profiled,
        masking,
    };
    asking
        .write(&read.account, &read.held)
        .await
        .map_err(|(why, took)| Stopped {
            standing: None,
            why,
            took,
        })
}

/// The diff putting the preset `profiled` names back over a hand edit makes for
/// `curator`, journalled before it is put back: why not where the curator or the
/// catalogue cannot be read or the journal cannot be written.
pub(super) async fn recorded(
    ctx: &Ctx,
    fillers: &Fillers,
    adapter: &sync::Adapter,
    curator: &Filler,
    profiled: &Profiled,
    masking: &[String],
) -> Result<(), String> {
    let catalogued = adapter.intended(profiled).await;
    let read = accounted(ctx, fillers, curator, profiled, catalogued, masking)
        .await
        .map_err(|(_, why)| why)?;
    let asking = Asking {
        ctx,
        adapter,
        curate: &read.curate,
        curator,
        profiled,
        masking,
    };
    asking.journalled(&read.account)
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
