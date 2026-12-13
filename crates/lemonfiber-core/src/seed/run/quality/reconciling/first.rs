//! A curator whose sync holds no preset for it yet, handed its first while the sync's
//! catalogue cannot be read: recorded in the journal as handed with no diff, written,
//! and left waiting for the sync to fetch its catalogue.

use lemonfiber_contract::capabilities::quality::sync;

use super::super::proving::{read_curator, waiting, written};
use super::{journalled, said, Stopped};
use crate::app::Ctx;
use crate::journal::Kind;
use crate::model::{QualitySync, SyncApplied};
use crate::ports::service::{Applied, Failure, Profiled, Syncing as _};
use crate::wiring::{Filler, Fillers};

/// A curator whose sync holds no preset for it yet, handed its first while the sync's
/// catalogue cannot be read.
pub(super) struct First<'a> {
    /// The run asking.
    pub(super) ctx: &'a Ctx,
    /// Every filler of the stack.
    pub(super) fillers: &'a Fillers,
    /// The sync, over `quality.sync`.
    pub(super) adapter: &'a sync::Adapter,
    /// The curator.
    pub(super) curator: &'a Filler,
    /// The curator as the sync is asked about it.
    pub(super) profiled: &'a Profiled,
    /// Every secret the sync's and the curator's words are masked against.
    pub(super) masking: &'a [String],
    /// The operation the run handing it is journalled under.
    pub(super) operation: &'static str,
}

impl First<'_> {
    /// The preset handed once the curator answers, recorded first in the journal as
    /// handed with no diff since the catalogue could not be read as `unread` says: how the
    /// sync takes it up, or why nothing was handed.
    pub(super) async fn handed(&self, unread: &str) -> Result<Applied, Stopped> {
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
            self.operation,
            Kind::QualitySynced {
                curator: self.curator.name.clone(),
                diff: crate::model::SyncDiff::default(),
                unread: Some(crate::journal::Unread {
                    preset: self.profiled.preset.label().to_owned(),
                    why: super::super::masked::said(unread, self.masking),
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
    pub(super) async fn in_run(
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
                let kept = match super::super::masked::named(&edit.path, self.masking) {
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
