//! What the engine brought back at a restart before the data drive was there.

use std::time::Duration;

use super::{kept, reachable, BOOT};
use crate::app::engine::grounded::{self, Standing};
use crate::app::watch::over::{self, Ended, Halt, Over, Turned};
use crate::app::Ctx;
use crate::error::{Problem, Remedy, State};

/// How many times the engine is waited for before what runs over a missing drive is left
/// alone.
const WAITS: u32 = 2;

/// What putting right what ran over the data drive came to.
pub(super) enum Drive {
    /// Nothing had to be stopped.
    Settled,
    /// The drive is missing: what was stopped, and what starts it again.
    Missing(Box<Problem>),
    /// The drive is missing and the engine never said what runs over it: what is said of that.
    Unasked(Box<Problem>),
}

/// Put right what the engine brought back before the data drive was there: restart it where
/// the drive turned up behind it, and stop it where the drive stays away.
pub(super) async fn over_a_missing_drive(ctx: &Ctx, (looks, again): (u32, Duration)) -> Drive {
    let root = grounded::location(ctx).filter(|_| !ctx.dry_run);
    let Some(root) = root else {
        return Drive::Settled;
    };
    let volume = ctx.seams.volume.as_ref();
    let forms = crate::app::autostart::load(ctx).forms().to_vec();
    let away = match over::looked(ctx, volume, root).await {
        Some(Standing::Unsaid) => return Drive::Settled,
        Some(Standing::On(_)) => {
            Over::forms(ctx, root, &forms, BOOT)
                .await
                .restart_blind()
                .await;
            return Drive::Settled;
        }
        Some(Standing::Away(_)) => true,
        None => false,
    };
    let why = match over::awaited(ctx, volume, root, (looks, again)).await {
        Turned::Quiet => return Drive::Settled,
        Turned::Up { after_away, .. } => {
            let ran = Over::forms(ctx, root, &forms, BOOT).await;
            if away || after_away {
                ran.restart().await;
            } else {
                ran.restart_blind().await;
            }
            return Drive::Settled;
        }
        Turned::Away(why) => why,
    };
    let mut answered = false;
    for _ in 0..WAITS {
        if !reachable(ctx, looks, again).await {
            continue;
        }
        answered = true;
        let ran = Over::forms(ctx, root, &forms, BOOT).await;
        match ran.stop(volume, again).await {
            Ended::Stopped(halt) if !halt.found_nothing() => {
                return Drive::Missing(Box::new(missing(&why, &halt, &forms)));
            }
            Ended::Stopped(_) | Ended::Back(_) => return Drive::Settled,
            Ended::Quiet => {}
        }
    }
    if answered {
        Drive::Settled
    } else {
        Drive::Unasked(Box::new(unasked(&why, &forms)))
    }
}

/// Take away what stands stopped over the data drive, where that is there, so a start at boot
/// tried again after the drive went makes those containers anew.
pub(super) async fn made_anew(ctx: &Ctx, forms: &[String]) {
    let Some(root) = grounded::location(ctx).filter(|_| !ctx.dry_run) else {
        return;
    };
    let volume = ctx.seams.volume.as_ref();
    if let Some(Standing::On(_)) = over::looked(ctx, volume, root).await {
        let theirs = Over::forms(ctx, root, forms, BOOT).await;
        theirs.taken_away().await;
    }
}

/// The problem of a data drive that is missing where the engine never answered, so what it
/// brings back later runs over the folder that is left.
fn unasked(why: &Problem, forms: &[String]) -> Problem {
    Problem::new(
        why.code,
        format!(
            "The data drive is missing: {}. The container engine never answered, so lemonfiber \
             could stop nothing",
            why.summary
        ),
        "Nothing was started by lemonfiber. What the container engine brings back by itself runs \
         without the drive and writes to this machine's own disk, also after the drive is back, \
         until it is stopped and started again.",
        Remedy::new("Connect the data drive, then take the stack down and start it again")
            .with_detail(format!(
                "{} down, then {}",
                crate::PRODUCT,
                over::starts_again(forms)
            )),
    )
    .in_state(State::Guided)
}

/// Write down that the guard stops what runs over a data location that is gone.
pub(crate) async fn guard_stops(ctx: &Ctx) {
    kept::guarded(ctx).await;
}

/// Refuse a start nobody asks for of what the guard stopped at this restart: a drive that comes
/// back by itself starts nothing. A start somebody asks for ends that.
///
/// # Errors
///
/// Where nobody asks for it and the guard stopped the stack since this machine started.
pub(crate) async fn left_stopped(ctx: &Ctx) -> Result<(), Box<Problem>> {
    if !ctx.asker.is_nobody() {
        if !ctx.dry_run && kept::taken_up(ctx) {
            unguarded(ctx).await;
        }
        return Ok(());
    }
    if !kept::was_left_stopped(ctx).await {
        return Ok(());
    }
    let forms = crate::app::autostart::load(ctx).forms().to_vec();
    let root = ctx.settings.data_root.clone().unwrap_or_default();
    Err(Box::new(
        Problem::new(
            crate::error::codes::life::NO_DATA_LOCATION,
            format!(
                "The data drive was missing after this machine started, so the guard stopped \
                 what ran over {}",
                root.display()
            ),
            "Nothing was started. A drive that comes back by itself starts nothing, since \
             lemonfiber cannot tell whether what is on it can be trusted.",
            Remedy::new("Check that the data drive is connected, then start the stack")
                .with_detail(over::starts_again(&forms)),
        )
        .in_state(State::Guided),
    ))
}

/// Say that the guard, which ends once it stops the stack, has to be started again too, where
/// the operator has it and it does not run.
async fn unguarded(ctx: &Ctx) {
    if let Some(command) = over::guards_again(ctx).await {
        let said = format!(
            "the guard ended when it stopped the stack over the missing data drive, and does not \
             start again by itself; this starts it: {command}"
        );
        ctx.narrator.say(&said).await;
    }
}

/// The problem of a data drive that stayed away after a restart while services ran over where
/// it was.
fn missing(why: &Problem, halt: &Halt, forms: &[String]) -> Problem {
    let mut said = vec![format!("The data drive is missing: {}", why.summary)];
    said.extend(halt.said());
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
const WROTE_ELSEWHERE: &str =
    "Docker had started them before lemonfiber could look, so they wrote to this machine's own \
     disk in place of the drive. What they wrote there was left as it is";
