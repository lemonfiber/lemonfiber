//! Taking lemonfiber off this machine.
//!
//! Two errands over one answer, the shape a forget and a reclaim both take: asked
//! without an agreement it enumerates and touches nothing, asked with one it removes
//! exactly what it enumerated. Both answer with the same value, because what is
//! agreed to has to be what was read — a removal that summarised a manifest in
//! different words would be a second account of the same thing, and the operator
//! would be agreeing to the summary.
//!
//! **Nothing here refuses over a broken machine.** A wedged stack is a common reason
//! to uninstall. An unreadable configuration, an unreachable daemon and a stack
//! description that will not parse are each recorded as a gap in the manifest and
//! everything else goes on — because the alternative is a product that is hardest to
//! remove exactly when somebody most wants it gone.
//!
//! **The one tier that reaches the library takes an agreement of its own.** Not a
//! flag: the name of the reading, built over the list and the size in the words they
//! were shown in, so a yes given against one disk cannot be spent on another.

mod gathering;
mod lines;
mod removing;
mod unbacked;

pub(crate) use removing::backups;

use crate::error::{Problem, Remedy, State};
use crate::uninstall::{
    against, naming, reclaimable, Backups, Manifest, Removal, Tier, Uninstall, ANOTHER_READING,
    BESIDE, NEEDS_AGREEING,
};

use crate::app::command::Removing;
use crate::app::hosting::jobs::Job;
use crate::app::Ctx;

/// What a removal would come to, or what it came to.
///
/// # Errors
///
/// Returns a [`Problem`] where the tier that takes the library was confirmed without
/// an agreement, or where an agreement names a reading that is not the one standing
/// now. Nothing else here refuses: a machine too broken to read is a machine this
/// still has to be able to leave.
pub(crate) async fn uninstall(ctx: &Ctx, asked: Removing) -> Result<Uninstall, Box<Problem>> {
    let manifest = survey(ctx, asked.tier).await;

    if !asked.goes_ahead() {
        return Ok(answered(manifest, Removal::Surveyed));
    }
    held(&asked, &manifest)?;

    // A rehearsal ends where a confirmed run begins, which is what `--dry-run` means
    // everywhere else in this product: the agreement was given and taken, and nothing
    // was touched.
    if ctx.dry_run {
        return Ok(answered(manifest, Removal::Confirmed));
    }

    let removed = removing::remove(ctx, &asked, &manifest).await;
    ctx.unset();
    let (removal, still_going, unseen) = removed?;
    Ok(Uninstall {
        still_going,
        unseen,
        ..answered(manifest, removal)
    })
}

/// The manifest and what became of it, as one answer.
fn answered(manifest: Manifest, removal: Removal) -> Uninstall {
    Uninstall {
        manifest,
        removal,
        still_going: Vec::new(),
        unseen: None,
        rehearsed: false,
    }
}

/// Whether this run holds what it takes to act.
///
/// Two rules, checked in the order they are read. The tier that takes the library
/// needs an agreement at all; and any agreement given must name the reading that
/// stands now, whichever tier it was given for — a yes carried over from a run that
/// listed different things is a yes to something nobody saw.
fn held(asked: &Removing, manifest: &Manifest) -> Result<(), Box<Problem>> {
    match asked.agreement.as_deref() {
        None if asked.tier.needs_its_own_agreement() => Err(Box::new(needs_agreeing(
            &manifest.agreement,
            manifest.bytes,
        ))),
        Some(given) if given != manifest.agreement => {
            Err(Box::new(another_reading(&manifest.agreement)))
        }
        None | Some(_) => match asked.without_backup.as_deref() {
            Some(given) if given != manifest.agreement => {
                Err(Box::new(another_reading(&manifest.agreement)))
            }
            None | Some(_) => Ok(()),
        },
    }
}

/// Everything one tier reaches, read and judged.
async fn survey(ctx: &Ctx, tier: Tier) -> Manifest {
    let gathered = gathering::gather(ctx, tier).await;

    let foreign = gathered.walked.foreign();

    let items = lines::items(tier, &ctx.settings.project, &gathered, &foreign);
    let bytes = reclaimable(&items);
    let agreement = naming(tier, &items, &foreign, gathered.volume.as_deref());

    Manifest {
        tier,
        removes: tier.removes().to_owned(),
        keeps: tier.keeps().to_owned(),
        bytes,
        outside: BESIDE
            .iter()
            .zip(gathered.found.iter())
            .map(|(entry, found)| against(entry, ctx.environment, *found))
            .collect(),
        backup: (tier.touches_configuration()
            && !gathered.backups.as_ref().is_some_and(|left| left.alone))
        .then(|| BACKUP.to_owned()),
        unbacked: gathered.unbacked,
        backups: gathered
            .backups
            .filter(|_| matches!(tier, Tier::Configuration | Tier::Media))
            .map(|left| Backups {
                alone: left.alone && !gathered.jobs.iter().any(Job::ours),
                ..left
            }),
        items,
        foreign,
        volume: gathered.volume,
        coming: gathered.coming,
        coming_unread: gathered.coming_unread,
        confidence: gathered.confidence,
        agreement,
    }
}

/// What is said about the backup taken before anything that cannot be made again goes.
///
/// A statement rather than advice. Telling somebody to run `lemonfiber backup` first
/// would put the one step that makes a removal survivable on the far side of a
/// sentence they had to read, agree with and act on. It is taken after the stop and
/// before the destruction, and a capture that fails stops the removal.
const BACKUP: &str = "A backup is taken before any of this goes — after the services stop \
     and before anything is removed — so this machine can be set up like it is now again. \
     It stays here beside your earlier ones, which stay too: remove them yourself once you are \
     sure. lemonfiber restore puts one back on a new install, which is a great deal less work \
     than answering setup again. When a new install prunes its own backups it leaves the \
     one made now, or the newest there is where no file was there to copy, until you remove it \
     or restore everything from a backup; the others count among the ones it keeps. If that backup cannot be taken, nothing is removed.";

/// The tier that takes the library was confirmed without an agreement.
fn needs_agreeing(agreement: &str, bytes: u64) -> Problem {
    let size = crate::bytes::humanize(bytes);
    Problem::new(
        NEEDS_AGREEING,
        format!("Removing your library would destroy {size}, and that takes its own answer"),
        format!(
            "Every other removal here leaves your library where it is, and this one \
             does not. {size} of content you may have spent years building is not \
             something a yes meant for the containers should be able to take, so this \
             tier is answered by the name the reading printed rather than by a flag."
        ),
        Remedy::new("Read what would go, then answer that reading by its own name")
            .with_detail(format!("lemonfiber uninstall media --agreed {agreement}")),
    )
    .in_state(State::Guided)
}

/// The agreement names a reading that is not the one standing now.
fn another_reading(agreement: &str) -> Problem {
    Problem::new(
        ANOTHER_READING,
        "That agreement was given for a different reading of this machine",
        "Everything you read before answering is in the name a reading goes by — the \
         list, what each line occupies, what was found beside the library, and what \
         sort of drive it is on. Something has changed since, so acting on this answer \
         would be acting on something nobody saw.",
        Remedy::new("Read it again, and answer the name it prints")
            .with_detail(format!("the reading standing now is {agreement}")),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
