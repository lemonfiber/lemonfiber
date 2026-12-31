//! Choosing the audio format for music, and carrying it out.
//!
//! Music has no resolution, so its quality is an [`audio::Format`](crate::audio)
//! rather than a resolution preset — and no community profile configures it, so the
//! choice is applied straight to the music service through its API. Unlike a
//! resolution preset, which is recorded and picked up when the stack is next written,
//! this both records the choice and applies it now.
//!
//! The choice is recorded first, so it is remembered even when the service cannot be
//! reached; a rehearsal records nothing and applies nothing.

use super::targets::{managed_fillers, project_directory};
use super::Ctx;
use crate::audio::Format;
use crate::error::Problem;
use crate::model::{Disposition, MusicReport, Triggered};
use crate::ports::media::MUSIC;
use crate::ports::service::MusicQuality;
use crate::reconfigure::Yes;

/// What choosing the format on record already changes.
const AGAIN: &str = "This format is the one on record already, so nothing on record changes: \
                     it is only applied to the music service again.";

/// [`music`], as the outcome a command answers with.
pub(super) async fn chosen(
    ctx: &Ctx,
    format: Format,
    yes: &Yes,
) -> Result<super::Outcome, Box<Problem>> {
    music(ctx, format, yes).await.map(super::Outcome::Music)
}

/// Record the audio format for music and apply it to the music service, reporting what
/// became of both.
///
/// A rehearsal, and a choice nobody said `yes` to, record nothing and apply nothing, and the
/// latter carries the offer that agrees to it. Otherwise the choice is saved and
/// then applied best-effort: a service not yet started, or a stack that cannot be read,
/// is reported as not-started rather than failing the command, because the choice is
/// recorded regardless and applying it again once the service is up will reach it.
pub(crate) async fn music(
    ctx: &Ctx,
    format: Format,
    yes: &Yes,
) -> Result<MusicReport, Box<Problem>> {
    let mut selection = super::quality::load_selection(ctx)?;
    let replaces = selection
        .music_chosen()
        .then(|| super::quality::music_choice(selection.music()));
    let changes = if selection.music_chosen() && selection.music() == format {
        AGAIN
    } else {
        crate::quality::CHANGES
    };
    let before = super::quality::said(&selection);
    selection.set_music(format);
    let words = [before.as_str(), &super::quality::said(&selection)];
    let offer = super::quality::offered(ctx, yes, &words);
    let choice = super::quality::music_choice(format);

    if ctx.dry_run || offer.is_some() {
        let disposition = if offer.is_some() {
            Disposition::Pending
        } else {
            Disposition::Rehearsed
        };
        return Ok(MusicReport {
            rehearsed: false,
            choice,
            replaces,
            disposition,
            offer,
            outcome: None,
            changes: changes.to_owned(),
        });
    }

    super::quality::save_selection(ctx, &selection)?;
    let outcome = apply(ctx, format).await;
    Ok(MusicReport {
        rehearsed: false,
        choice,
        replaces,
        disposition: Disposition::Recorded,
        offer: None,
        outcome: Some(outcome),
        changes: changes.to_owned(),
    })
}

/// Apply the format to the music service, reading what it said. One the operator declared
/// unmanaged is left as it is and reported so. A stack that cannot be
/// read, or no music service in it, or one that has not finished starting, is reported
/// not-started — the choice is already recorded, and a later run reaches the service.
async fn apply(ctx: &Ctx, format: Format) -> Triggered {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Triggered::NotStarted;
    };
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = managed_fillers(ctx, &manifest, project.as_deref());
    let files = |media_types: &[String]| media_types.iter().any(|media| media == MUSIC);
    let Some(curator) = crate::seed::run::curators(&fillers)
        .into_iter()
        .find(|curator| files(curator.media_types()))
    else {
        return if fillers.unmanaged().any(|one| files(&one.media_types)) {
            Triggered::Failed {
                detail: crate::unmanaged::UNWRITTEN.to_owned(),
            }
        } else {
            Triggered::NotStarted
        };
    };
    match curator.client(ctx).await {
        None => Triggered::NotStarted,
        Some(service) => match service.apply_music_format(format).await {
            Ok(()) => Triggered::Started,
            Err(failure) => Triggered::Failed {
                detail: failure.to_string(),
            },
        },
    }
}

#[cfg(test)]
mod tests;
