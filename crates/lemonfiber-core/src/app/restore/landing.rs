//! Putting an archive back: every check first, a copy beside what it replaces, all of it in
//! place or none, and what a restore owes once it is.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::app::hosting::renewing;
use crate::app::plugins::aside::{mended_under, still_kept};
use crate::app::{engine, project, quiesced, scheduled, Ctx};
use crate::archive::Archiving;
use crate::backup::{self, Grounds, Relocation, Scope};
use crate::config::paths::Paths;
use crate::config::{self, store};
use crate::copying::{Meter, Starting, What};
use crate::device_keys;
use crate::error::codes::restore::STILL_RUNNING;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::uninstall::in_place;

use super::copy::{copied, Copy};
use super::keeping::First;
use super::refusals::{needs_repoint, not_repointed, occupied};
use super::refused::{unread, Refused};
use super::reviving::{self, Standing};
use super::settled::Settled;
use super::whole::{followed, switched, unwritten, Landed, Revoked};
use super::{awaiting, forgetting, household, inspect, keeping, naming, withheld, Report, RESTORE};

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
    /// The reading of what is lost without a backup made first that the operator agreed to.
    pub(super) without_backup: Option<&'a str>,
}

/// The archive put back with the stack held, no device key standing after it.
///
/// Where it `is_whole`, holding the whole stack, an update of a plugin that was cut off is not
/// settled first: once the archive has landed the machine is the backup's, and what that update kept
/// is moved out of the way. Any other archive waits for that update to be settled.
///
/// # Errors
///
/// Returns the refusal where a scheduled run does not end, where the stack is not confirmed
/// stopped, for any reason [`restored`] gives, and where something a landed restore owes could not be done.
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
    let _rested = scheduled::rested(ctx, claim, RESTORE, None).await?;
    quiesced::required(ctx, STILL_RUNNING, RESTORE).await?;
    let restored = restored(ctx, archives, asked).await?;
    let owed = followed(ctx, archives, is_whole, &restored.landed.revoked.devices).await;
    let mut report = restored.report;
    report.undeleted = restored.landed.settled(ctx, restored.discarded).await;
    if is_whole {
        let renewed = renewing::renewed(ctx).await;
        report.restarted = renewed.restarted;
        report.outdated = renewed.outdated;
        report.outdated.push(renewing::console());
    }
    if let Some(household) = household::settled(ctx, claim).await {
        report.household = household;
    }
    restored
        .unsettled
        .map_or(Ok(()), |why| Err(still_kept(ctx, why)))?;
    report.set_aside = owed?;
    let services = match &report.scope {
        Scope::Service { name } => vec![name.clone()],
        Scope::WholeStack | Scope::Existing { .. } => Vec::new(),
    };
    (report.stranded, report.give_back) = project::given_back(ctx, &services).await;
    Ok(report)
}

/// A restore whose every part is in place, and what is left of it to do.
pub(super) struct Restored {
    /// What it did.
    pub(super) report: Report,
    /// What it replaced, still beside it.
    landed: Landed,
    /// What one that was cut off left, and nothing needs.
    discarded: Vec<PathBuf>,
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
/// back, with the record of who holds the services written back as it was, and has revoked
/// nothing; where it could not put everything back, it says what lies where.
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
        &backup::releases::running(ctx),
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
    let mut copy = copy?;
    let is_whole = *scope == Scope::WholeStack;
    let readied = readied(
        ctx,
        paths,
        &mut copy,
        standing.as_ref(),
        preview.relocation.as_ref(),
    );
    let stack = paths.stack();
    let lifted = in_place::lifted(&stack);
    let lay = (stack.as_path(), &lifted.places);
    let clear = in_the_way(&lifted.others).map_or(Ok(()), |at| Err(Box::new(occupied(at))));
    let kept = match clear.and(readied) {
        Ok(revoked) => keeping::kept(ctx, asked.archive, scope, asked.without_backup)
            .await
            .map(|first| (revoked, first)),
        Err(refused) => Err(refused),
    };
    let (revoked, first) = match kept {
        Ok(kept) => kept,
        Err(refused) => return Err(turned_back(ctx, &copy, lay, refused.into()).await),
    };
    let made = preview.manifest.created_at;
    let replacing = (is_whole, revoked, &first);
    let placed = placed(ctx, paths, (&copy, made), owed, replacing).await;
    let (landed, is_protected) = match placed {
        Ok(placed) => placed,
        Err(refused) => {
            awaiting::returned(ctx);
            return Err(turned_back(ctx, &copy, lay, refused).await);
        }
    };
    let (keys, unsettled) = match Refused::settled(keyed(ctx, paths, standing).await) {
        Ok(keys) => (keys, None),
        Err(refused) => (reviving::Landed::default(), Some(refused.problem)),
    };
    let settled = match scope {
        Scope::Service { name } => Settled::replaced(ctx, name).await,
        Scope::WholeStack | Scope::Existing { .. } => keys.settled,
    };
    Ok(Restored {
        report: Report {
            scope: preview.manifest.scope,
            from_version: preview.manifest.product_version,
            relocated: preview.relocation,
            keys_again: keys.again,
            claims_revoked: keys.claims,
            core_keys: settled.keys,
            core_keys_unread: settled.unread,
            set_aside: Vec::new(),
            raised: copy.raised(),
            earlier: copy.earlier(ctx).await,
            undeleted: Vec::new(),
            restarted: Vec::new(),
            outdated: Vec::new(),
            stranded: Vec::new(),
            give_back: Vec::new(),
            kept_first: first
                .name()
                .and_then(|name| awaiting::first(ctx, name, is_protected)),
            nothing_leads_back: first == First::Without,
            household: household::outside(ctx, paths, &copy).unwrap_or_default(),
        },
        discarded: copy.discarded(),
        landed,
        unsettled,
    })
}

/// The first of `others`, which are where a removal had left a file, that is no directory: what
/// is restored would take its place.
fn in_the_way(others: &[PathBuf]) -> Option<&Path> {
    let mut others = others.iter().map(PathBuf::as_path);
    others.find(|at| !at.is_dir())
}

/// `copy`, of a backup `made` then, put in the place of what it replaces, once who is to be kept out
/// of it is known, what it puts back is noted and what is `owed` to be forgotten is. Answers it with
/// whether `first`, the backup of what it replaces, is the protected one.
///
/// # Errors
///
/// Returns the refusal, and whether anything is left where it does not belong.
async fn placed(
    ctx: &Ctx,
    paths: &Paths,
    (copy, made): (&Copy, Instant),
    owed: Option<crate::seed::run::owning::Forgetting>,
    (is_whole, revoked, first): (bool, Revoked, &First),
) -> Result<(Landed, bool), Refused> {
    let leaving = household::asked(ctx, paths, copy, made).await?;
    let restoring = awaiting::Restoring {
        services: &copy.served(),
        backup: first.name(),
        is_whole,
    };
    let is_protected = awaiting::noted(ctx, &restoring)?;
    let places = copy.places();
    unwritten(ctx, &places).await?;
    let forgot = forgetting::done(owed)?;
    let landed = switched(paths, places, forgot, is_whole, (revoked, leaving))?;
    Ok((landed, is_protected))
}

/// The refusal of a restore whose `copy` did not take its place, as `refused` says: the copy goes
/// where nothing was replaced, with the files that lay in `places` of `stack` laid there again, and
/// stays where something could not be put back.
pub(super) async fn turned_back(
    ctx: &Ctx,
    copy: &Copy,
    (stack, places): (&Path, &BTreeSet<PathBuf>),
    refused: Refused,
) -> Box<Problem> {
    if refused.overwrote {
        return still_kept(ctx, refused.problem);
    }
    in_place::left(stack, places, &ctx.settings.project);
    copy.let_go(ctx).await;
    refused.problem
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

/// Make `copy` what is to stand here: without anything that was taken away since, with no device
/// key that stands, and with settings that name this machine's data root where `relocation`
/// says they are to. Answers what stops working once it is in place.
///
/// # Errors
///
/// Returns the refusal where one of its files could not be read or written.
fn readied(
    ctx: &Ctx,
    paths: &Paths,
    copy: &mut Copy,
    standing: Option<&Standing>,
    relocation: Option<&Relocation>,
) -> Result<Revoked, Box<Problem>> {
    let mut revoked = Revoked::default();
    let today = paths.config_dir().join(device_keys::FILE);
    if standing.is_some() || !matches!(today.try_exists(), Ok(false)) {
        let now = ctx.stamp();
        let config = copy.configuration(paths.config_dir(), now.seconds())?;
        revoked.devices = device_keys::run::spent(&today, &config.join(device_keys::FILE), now)?;
    }
    let ours = copy.ours();
    if let Some(standing) = standing {
        standing.staged(&ours).map_err(|fault| unread(&fault))?;
        (revoked.again, revoked.claims) = standing.revoked();
    }
    let configured = ours.iter().find(|(target, _)| target == paths.config_dir());
    if let Some((config, staged)) = configured {
        withheld::kept_out(config, staged, ctx.stamp())?;
    }
    let Some(relocation) = relocation else {
        return Ok(revoked);
    };
    let settings = paths.env_file();
    let staged = ours
        .iter()
        .filter_map(|(target, staged)| Some(staged.join(settings.strip_prefix(target).ok()?)))
        .find(|staged| staged.exists());
    if let Some(staged) = staged {
        store::set(&staged, config::DATA_ROOT_KEY, &relocation.now)
            .map_err(|failure| Box::new(not_repointed(&failure.problem())))?;
    }
    Ok(revoked)
}
