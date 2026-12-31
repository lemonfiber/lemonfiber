//! Going on with a removal of the configuration without a backup, where Docker does not answer
//! and none can be made: what that loses, and the refusal that asks for it.

use crate::app::Ctx;
use crate::error::codes::backup::STILL_RUNNING;
use crate::error::codes::gone::NOT_BACKED_UP;
use crate::error::{Problem, Remedy, State};
use crate::uninstall::{in_place, Backups, Tier, Unbacked};

/// Why a removal removed nothing.
pub(super) enum Refused {
    /// This is lost for good with it, and nobody agreed to going on without a backup.
    Unbacked(Unbacked),
    /// Anything else that stands in its way.
    Otherwise(Box<Problem>),
}

impl From<Box<Problem>> for Refused {
    fn from(why: Box<Problem>) -> Self {
        Self::Otherwise(why)
    }
}

/// What a removal of `tier` without a backup loses, where Docker does not answer and there is
/// more to lose than the backups `left`.
pub(super) async fn standing(ctx: &Ctx, tier: Tier, left: Option<&Backups>) -> Option<Unbacked> {
    let paths = &ctx.archives.as_ref()?.paths;
    if !tier.touches_configuration() || left.is_some_and(|left| left.alone) || answers(ctx).await {
        return None;
    }
    let services = crate::stored::run::services(paths);
    let named: Vec<&str> = services.iter().map(|one| one.service.as_str()).collect();
    let theirs = if named.is_empty() {
        String::new()
    } else {
        format!(
            ", and each service's own files, its settings, accounts and history among them: {}",
            named.join(", ")
        )
    };
    Some(Unbacked {
        said: format!(
            "Docker does not answer, so no backup can be made. Going on without one takes for \
             good everything lemonfiber keeps on this machine but the backups made before{theirs}."
        ),
        services,
        unseen: in_place::unseen(&ctx.settings.project),
    })
}

/// Whether Docker says what it holds of the stack.
pub(super) async fn answers(ctx: &Ctx) -> bool {
    ctx.seams.engine.list(&ctx.settings.project).await.is_ok()
}

/// Whether `refused` is what a backup says where Docker does not answer, which it still does
/// not.
pub(super) async fn is_unanswered(ctx: &Ctx, refused: &Problem) -> bool {
    refused.code == STILL_RUNNING && !answers(ctx).await
}

/// The refusal for a removal nobody agreed to have carried out without the backup that comes
/// before it: what `unbacked` loses, and both ways on from the reading `agreement` names.
pub(super) fn refused(unbacked: &Unbacked, agreement: &str) -> Problem {
    let unseen = &unbacked.unseen;
    Problem::new(
        NOT_BACKED_UP,
        "The backup that comes before a removal cannot be made while Docker does not answer",
        format!(
            "Nothing has been removed. {} {} The command that does: {}",
            unbacked.said, unseen.said, unseen.clean_up
        ),
        Remedy::new("Start Docker, then ask for the removal again: it makes the backup first")
            .with_detail("lemonfiber uninstall configuration --confirm"),
    )
    .or_try(
        Remedy::new("Or go on without a backup, which is an answer of its own").with_detail(
            format!("lemonfiber uninstall configuration --without-backup {agreement}"),
        ),
    )
    .in_state(State::Guided)
}
