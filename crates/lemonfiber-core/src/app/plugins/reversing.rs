//! Putting an install back: its containers off, its files back, the directories it made
//! for its own services taken away with what they hold, and the stack's own services it
//! was moving in place of started again.

use std::path::Path;

use crate::instant::Instant;
use crate::plugin::Installed;

use super::super::putting_back::{Left, Reversal};
use super::super::Ctx;

mod emptied;
pub(super) use emptied::naming;

/// Why the stack's own service may start over what an install that was cut off left.
const UNKEPT: &str = "an install of it that was cut off before left something here, and its \
                      record could not be kept, so the next start may take what is there for the \
                      stack's own";

/// Put an install back as [`reversing`] does, forgetting first every record that
/// lemonfiber holds one of its services. One that could not be forgotten speaks for this install
/// alone, so it opens nothing of a later one.
pub(super) async fn uninstalled(
    ctx: &Ctx,
    would: &Installed,
    stack: &Path,
    stamp: Instant,
) -> Reversal {
    let _ = crate::seed::run::owning::forgotten(ctx, would);
    reversing(ctx, would, stack, stamp).await
}

/// Take an update's new version `would` off as [`reversing`] does, putting back first what
/// the baseline recorded of who holds its services and those of the version it replaced,
/// `was`, as it was `held` under `was`'s install before the update.
pub(super) async fn unupdated(
    ctx: &Ctx,
    (would, was, held): (&Installed, &Installed, &crate::seed::run::owning::Under),
    stack: &Path,
    stamp: Instant,
) -> Reversal {
    crate::seed::run::owning::carried_back(ctx, (would, was), held);
    reversing(ctx, would, stack, stamp).await
}

/// Put the install back, container first and then the files.
///
/// The container is not a journal entry — nothing on disk records that it is running —
/// so it comes off here, and everything after it is the rollback layer reversing the
/// entries the writing already made. A removal that the engine would not carry out is
/// reported rather than raised: this runs inside an install that is already failing,
/// and stopping at the first difficulty would leave more behind than carrying on does.
///
/// **A run that wrote nothing has nothing to put back, and that is not a second
/// failure.** An install records only what it actually had to make, so one that found
/// every directory and every document already there — the leftovers of an earlier run
/// that got as far as writing them — journals nothing under its own stamp, and the
/// rollback layer has no run of that stamp to find. What went back is then nothing,
/// which is the true answer: those files belong to the run that wrote them and are on
/// the record under it.
///
/// What the reversal could not take away because something was put inside it, the run
/// having made it for its own services, goes after the files with what it holds, before
/// the stack's own services are brought back ([`emptied`]).
///
/// **An install before this one that was cut off stays one that was.** What it made is on the
/// record under its own run and stays, so its record is kept again, and the stack's own service
/// of that id is started by nothing until the plugin is installed or that run is put back.
pub(super) async fn reversing(
    ctx: &Ctx,
    would: &Installed,
    stack: &Path,
    stamp: Instant,
) -> Reversal {
    let stood = crate::settings::before::begun(ctx, &would.plugin).map_or_else(
        |_| Some(Vec::new()),
        |begun| begun.map(|begun| begun.stood.unwrap_or_default()),
    );
    let off = super::proving::removed(ctx, would, stack).await;
    let mut back = files_back(ctx, would, stack, stamp).await;
    if !off {
        back.left.push(still_running(&would.plugin));
    }
    back.left
        .extend(super::bringing_back::brought_back(ctx, would, stood.as_deref()).await);
    back
}

/// Put back every file the install of `would` stamped `stamp` wrote, and take away the
/// directories it made for its services; no container of theirs is taken off.
pub(super) async fn files_back(
    ctx: &Ctx,
    would: &Installed,
    stack: &Path,
    stamp: Instant,
) -> Reversal {
    super::super::project::picturing::cleared(ctx, would);
    let mut back = super::super::putting_back::unwound(ctx, stamp)
        .await
        .unwrap_or_else(|refused| unreversed(would, *refused));
    emptied::emptied(ctx, would, stack, stamp)
        .await
        .into(&mut back);
    let kept = crate::settings::before::kept_again(ctx, &|_| false);
    back.left.extend(unkept(would, kept));
    back
}

/// Take away each directory the install of `would` stamped `stamp` made for its services beneath
/// `stack`, with what they wrote into it, and say so in `back`.
pub(crate) async fn without_its_directories(
    ctx: &Ctx,
    would: &Installed,
    (stack, stamp): (&Path, Instant),
    back: &mut Reversal,
) {
    emptied::emptied(ctx, would, stack, stamp).await.into(back);
}

/// What is left standing where the record an earlier install of `would` kept, which was cut off,
/// could not be `kept` again.
pub(super) fn unkept(would: &Installed, kept: std::io::Result<()>) -> Option<Left> {
    let why = kept.err()?;
    Some(Left {
        target: would.plugin.clone(),
        because: format!("{UNKEPT}: {why}"),
    })
}

/// What a reversal of `would` that was `refused` came to: nothing to put back where its run
/// wrote nothing, and otherwise what stands of it, with why.
fn unreversed(would: &Installed, refused: crate::error::Problem) -> Reversal {
    let wrote = refused.code != crate::error::codes::undo::NO_SUCH_RUN;
    let said: Vec<String> = [refused.meaning]
        .into_iter()
        .chain(refused.detail)
        .collect();
    let standing = Left {
        target: would.plugin.clone(),
        because: format!("it could not be put back whole: {}", said.join(" ")),
    };
    Reversal {
        left: wrote.then_some(standing).into_iter().collect(),
        ..Reversal::default()
    }
}

/// What the machine holds now, read off what the putting back actually did.
///
/// Written after the reversal rather than beside the failure, because a sentence
/// written where the failure is raised is a promise about work that has not happened
/// yet — and on the run where the reversal cannot finish it is false in exactly the
/// place an operator would act on it.
///
/// One sentence for every refusal that puts the install back, so two refusals cannot
/// describe the same machine differently.
pub(crate) fn left_behind(back: &Reversal) -> String {
    let removed = naming(back);
    if back.left.is_empty() {
        return format!(
            "The install was put back, and nothing is recorded as installed.{removed} \
             lemonfiber history says what went back."
        );
    }
    let standing = back
        .left
        .iter()
        .map(|one| format!("{} — {}", one.target, one.because))
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "The install was put back as far as it could go, and nothing is recorded as installed. \
         Still standing: {standing}.{removed}"
    )
}

/// What a reversal leaves standing where `plugin`'s container would not come off.
pub(crate) fn still_running(plugin: &str) -> Left {
    Left {
        target: plugin.to_owned(),
        because: "its container could not be taken off the machine, so it may still be \
                  running with nothing in the stack describing it"
            .to_owned(),
    }
}
