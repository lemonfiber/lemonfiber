//! Putting an archive back: every check first, a copy beside what it replaces, all of it in
//! place or none, and what a restore owes once it is.

use std::path::Path;
use std::sync::Arc;

use crate::app::plugins::aside::{mended_under, still_kept};
use crate::app::{engine, quiesced, Ctx};
use crate::archive::Archiving;
use crate::backup::{self, Grounds, Relocation, Scope};
use crate::config::paths::Paths;
use crate::config::{self, store};
use crate::copying::{Meter, Starting, What};
use crate::error::codes::restore::STILL_RUNNING;
use crate::error::{Diagnose as _, Problem};

use super::copy::{copied, Copy};
use super::refusals::{needs_repoint, not_repointed};
use super::refused::{unread, Refused};
use super::reviving::{self, Standing};
use super::whole::{followed, switched, Landed};
use super::{forgetting, inspect, naming, Report, RESTORE};

/// What a restore is made from, and what it is judged by.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked<'a> {
    /// The archive.
    pub(super) archive: &'a Path,
    /// The version of lemonfiber restoring it.
    pub(super) version: &'a str,
    /// The archive format that version reads.
    pub(super) schema: u32,
    /// The data root of this machine.
    pub(super) root: &'a Path,
    /// Whether the operator agreed to settings that name another one being changed to it.
    pub(super) repoint: bool,
}

/// The archive put back with the stack held, and every device key revoked once anything was
/// overwritten.
///
/// Where it `is_whole`, holding the whole stack, an update of a plugin that was cut off is not settled
/// first: once the archive has landed the machine is the backup's, and what that update kept
/// is moved out of the way. Any other archive waits for that update to be settled.
///
/// # Errors
///
/// Returns the refusal where the stack is not confirmed stopped, for any reason [`restored`]
/// gives, and where something a landed restore owes could not be done.
pub(super) async fn put_back(
    ctx: &Ctx,
    claim: &engine::Claim,
    archives: &Archiving,
    asked: &Asked<'_>,
    is_whole: bool,
) -> Result<Report, Box<Problem>> {
    if !is_whole {
        mended_under(ctx, claim).await?;
    }
    quiesced::required(ctx, STILL_RUNNING, RESTORE).await?;
    let restored = restored(ctx, archives, asked).await?;
    let owed = followed(ctx, archives, is_whole).await;
    let mut report = restored.report;
    report.undeleted = restored.landed.settled(ctx, restored.discarded).await;
    restored
        .unsettled
        .map_or(Ok(()), |why| Err(still_kept(ctx, why)))?;
    report.set_aside = owed?;
    Ok(report)
}

/// A restore whose every part is in place, and what is left of it to do.
pub(super) struct Restored {
    /// What it did.
    pub(super) report: Report,
    /// What it replaced, still beside it.
    landed: Landed,
    /// What one that was cut off left, and nothing needs.
    discarded: Vec<std::path::PathBuf>,
    /// Why what it did to the keys could not be settled or journaled, where it could not.
    unsettled: Option<Box<Problem>>,
}

/// Put the archive in the place of what it replaces once every check has passed.
///
/// Inspects first, so a corrupt, too-new, unrestorable or escaping archive is refused before
/// anything is overwritten. One taken against another data root is refused unless the
/// operator agreed to re-pointing, so paths that lead nowhere are never silently recreated;
/// its settings are pointed at this machine's in the copy, before any of it is put in place.
///
/// # Errors
///
/// Returns the refusal. A restore that is refused before its last rename has put everything
/// back, with the record of who holds the services written back as it was; where it could not
/// put everything back, every device key is revoked all the same.
pub(super) async fn restored(
    ctx: &Ctx,
    archives: &Archiving,
    asked: &Asked<'_>,
) -> Result<Restored, Box<Problem>> {
    let (paths, vault) = (&archives.paths, archives.vault.as_ref());
    let preview = inspect(
        asked.archive,
        asked.version,
        asked.schema,
        asked.root,
        vault,
    )
    .await?;
    if let Some(relocation) = preview.relocation.as_ref().filter(|_| !asked.repoint) {
        return Err(Box::new(needs_repoint(relocation)));
    }
    let scope = &preview.manifest.scope;
    naming::known(ctx, scope)?;
    let grounds = Grounds::of(ctx, paths);
    let areas = backup::restored_areas(&grounds, scope);
    let owed = forgetting::owed(ctx, scope)?;
    let standing = reviving::standing(ctx, paths, &areas).await?;
    let meter = Starting::of(ctx).begin(What::Restore, scope.clone(), 0, preview.manifest.areas());
    let copy = copied(
        ctx,
        vault,
        asked.archive,
        (&grounds, &areas),
        Arc::clone(&meter) as Arc<dyn Meter>,
    )
    .await;
    drop(meter);
    let copy = copy?;
    let is_whole = *scope == Scope::WholeStack;
    let placed = match readied(paths, &copy, standing.as_ref(), preview.relocation.as_ref())
        .and_then(|()| forgetting::done(owed))
    {
        Ok(forgot) => switched(paths, &copy, forgot, is_whole),
        Err(refused) => Err(refused.into()),
    };
    let landed = match placed {
        Ok(landed) => landed,
        Err(refused) if refused.overwrote => {
            return Err(overwritten(ctx, paths, standing, refused).await)
        }
        Err(refused) => {
            copy.let_go(ctx).await;
            return Err(refused.problem);
        }
    };
    let (keys, unsettled) = match Refused::settled(keyed(ctx, paths, standing).await) {
        Ok(keys) => (keys, None),
        Err(refused) => (reviving::Landed::default(), Some(refused.problem)),
    };
    Ok(Restored {
        report: Report {
            scope: preview.manifest.scope,
            from_version: preview.manifest.product_version,
            relocated: preview.relocation,
            keys_again: keys.again,
            claims_revoked: keys.claims,
            reseeding: keys.reseeding,
            set_aside: Vec::new(),
            raised: copy.raised(),
            earlier: copy.earlier(ctx).await,
            undeleted: Vec::new(),
        },
        discarded: copy.discarded(),
        landed,
        unsettled,
    })
}

/// What became of the keys `standing` corrected, now that files they are in were replaced.
async fn keyed(
    ctx: &Ctx,
    paths: &Paths,
    standing: Option<Standing>,
) -> Result<reviving::Landed, Box<Problem>> {
    match standing {
        Some(standing) => standing.landed(ctx, &paths.journal()).await,
        None => Ok(reviving::Landed::default()),
    }
}

/// What a restore `refused` with something left overwritten is answered with: every device key
/// is revoked, since any part of the backup may stand.
pub(super) async fn overwritten(
    ctx: &Ctx,
    paths: &Paths,
    standing: Option<Standing>,
    refused: Refused,
) -> Box<Problem> {
    let keys = keyed(ctx, paths, standing).await;
    let _ = crate::device_keys::run::restored(ctx, paths.config_dir()).await;
    still_kept(ctx, refused.keyed(&keys).problem)
}

/// Make `copy` what is to stand here: without a key that was taken away since, and with
/// settings that name this machine's data root where `relocation` says they are to.
///
/// # Errors
///
/// Returns the refusal where one of its files could not be read or written.
fn readied(
    paths: &Paths,
    copy: &Copy,
    standing: Option<&Standing>,
    relocation: Option<&Relocation>,
) -> Result<(), Box<Problem>> {
    let ours = copy.ours();
    if let Some(standing) = standing {
        standing.staged(&ours).map_err(|fault| unread(&fault))?;
    }
    let Some(relocation) = relocation else {
        return Ok(());
    };
    let settings = paths.env_file();
    let staged = ours
        .iter()
        .filter_map(|(target, staged)| Some(staged.join(settings.strip_prefix(target).ok()?)))
        .find(|staged| staged.exists());
    staged.map_or(Ok(()), |staged| {
        store::set(&staged, config::DATA_ROOT_KEY, &relocation.now)
            .map_err(|failure| Box::new(not_repointed(&failure.problem())))
    })
}
