//! What the engine brought back at a restart before the data drive was there.

use std::time::Duration;

use super::{reachable, BOOT};
use crate::app::engine::grounded::Standing;
use crate::app::watch::over::{self, Halt, Over, Turned};
use crate::app::Ctx;
use crate::error::{Problem, Remedy, State};

/// Put right what the engine brought back before the data drive was there: restart it where
/// the drive turned up behind it, and stop it where the drive stays away, answering then what
/// is missing and what was stopped. Nothing where nothing had to be stopped.
pub(super) async fn over_a_missing_drive(
    ctx: &Ctx,
    looks: (u32, Duration),
) -> Option<Box<Problem>> {
    let root = ctx.settings.data_root.as_deref().filter(|_| !ctx.dry_run)?;
    let volume = ctx.seams.volume.as_ref();
    let forms = crate::app::autostart::load(ctx).forms().to_vec();
    let turned = match over::looked(ctx, volume, root).await? {
        Standing::Unsaid => return None,
        Standing::On(_) => None,
        Standing::Away(_) => Some(over::awaited(ctx, volume, root, looks).await),
    };
    let (tries, again) = looks;
    if matches!(turned, Some(Turned::Away(_))) && !reachable(ctx, tries, again).await {
        return None;
    }
    let ran = Over::forms(ctx, root, &forms, BOOT).await;
    match turned {
        None => ran.restart_blind().await,
        Some(Turned::Up(_)) => ran.restart().await,
        Some(Turned::Quiet) => {}
        Some(Turned::Away(why)) => {
            let halt = ran.stop(again).await;
            return (!halt.found_nothing()).then(|| Box::new(missing(&why, &halt, &forms)));
        }
    }
    None
}

/// The problem of a data drive that stayed away after a restart while services ran over where
/// it was.
fn missing(why: &Problem, halt: &Halt, forms: &[String]) -> Problem {
    let mut said = vec![format!("The data drive is missing: {}", why.summary)];
    if !halt.services.is_empty() {
        said.push(format!("Stopped: {}", halt.services.join(", ")));
    }
    for one in &halt.unstopped {
        said.push(format!(
            "{} could not be stopped: {}",
            one.service, one.because
        ));
    }
    for one in &halt.outside {
        said.push(format!(
            "{} still runs over it; {} stops it",
            one.service,
            one.command.join(" ")
        ));
    }
    Problem::new(
        why.code,
        said.join(". "),
        WROTE_ELSEWHERE,
        Remedy::new("Connect the data drive, then start the stack")
            .with_detail(over::starts_again(forms)),
    )
    .in_state(State::Guided)
}

/// What services that ran over a missing data drive cost.
pub(super) const WROTE_ELSEWHERE: &str =
    "Docker had started them before lemonfiber could look, so they wrote to this machine's own \
     disk in place of the drive. What they wrote there was left as it is";
