//! The plugin a reversal leaves without the secret its services were given: its containers come
//! off the machine, as removing it takes them, and each of its files still there is written
//! without what went back.

use std::path::Path;

use crate::error::{Problem, Remedy};
use crate::journal::{Change, Kind};
use crate::plugin::Installed;
use crate::settings::before::Returned;

use super::naming::made;
use super::{Left, Noted, Reversal};
use crate::app::plugins::granting::keys;
use crate::app::plugins::{containers_off, still_running};
use crate::app::Ctx;

/// What to do where the record of what is installed cannot be read.
const RESTORED: &str = "Restore that file from a backup, then put it back again";

/// What becomes of the plugin a reversal leaves without its secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Containers {
    /// Its containers run, where they ran, and come off before its secrets go back.
    Standing,
    /// Its containers were taken off the machine already.
    Off,
    /// Its containers were taken off already, and whoever asked takes its files away.
    Removed,
}

/// What a reversal reads before it touches anything.
#[derive(Debug, Default)]
pub(super) struct Reading {
    /// Every running service that stops while the files it reads are written.
    pub(super) stopping: Vec<String>,
    /// The plugin left without its secrets, as the register holds it or as the install that
    /// did not get so far kept it.
    pub(super) going: Option<Installed>,
    /// What could not be read where that stops nothing, its plugin's containers being off.
    unread: Option<String>,
}

/// What could not be read of what a reversal has to stop, and what to do about it.
#[derive(Debug)]
pub(super) struct Unread {
    /// What it was, and why.
    pub(super) why: String,
    /// What to do about it.
    pub(super) remedy: Remedy,
}

/// What putting `run` back, which leaves `leaving` without its secrets, has to stop.
///
/// # Errors
///
/// What could not be read, where a container may run on what goes back.
pub(super) async fn read(
    ctx: &Ctx,
    run: &[&Change],
    (leaving, containers): (Option<&str>, Containers),
) -> Result<Reading, Unread> {
    let stopping = crate::app::recover::read_by(ctx, run, leaving).await;
    let going = match leaving {
        Some(plugin) if containers != Containers::Removed => recorded(ctx, plugin),
        _ => Ok(None),
    };
    if containers == Containers::Standing {
        return Ok(Reading {
            stopping: stopping.map_err(|why| Unread {
                why,
                remedy: Remedy::new(
                    "Check the container engine is running, then put it back again",
                ),
            })?,
            going: going.map_err(|why| Unread {
                why,
                remedy: Remedy::new(RESTORED),
            })?,
            unread: None,
        });
    }
    let unread = going.as_ref().err().cloned();
    Ok(Reading {
        stopping: stopping.unwrap_or_default(),
        going: going.unwrap_or_default(),
        unread,
    })
}

/// `plugin` as the register holds it, or as its install kept it until it does, holding none
/// of the grants that install gave it.
fn recorded(ctx: &Ctx, plugin: &str) -> Result<Option<Installed>, String> {
    let register = crate::app::plugins::read(ctx).map_err(|why| {
        format!(
            "the record of what is installed could not be read: {}",
            why.summary
        )
    })?;
    match register.holds(plugin) {
        Some(held) => Ok(Some(held.clone())),
        None => crate::settings::before::recorded(ctx, plugin).map(|kept| {
            kept.map(|kept| Installed {
                granted: Vec::new(),
                ..kept
            })
        }),
    }
}

/// Stop every key the core made for a service of the plugin whose files `run`, put back as `at`,
/// put on this machine, where its containers stand: whoever took them off stopped them already.
/// Answers the plugin whose keys it stopped.
///
/// # Errors
///
/// Where the plugin's services cannot be read, or a key of one could not be taken away.
pub(super) fn keyless(
    ctx: &Ctx,
    run: &[&Change],
    (at, containers): (&str, Containers),
) -> Result<Option<Installed>, Box<Problem>> {
    let brought = run
        .iter()
        .filter(|_| containers == Containers::Standing)
        .filter(|change| made(change) || matches!(change.kind, Kind::Made { .. }))
        .find_map(|change| crate::plugin::owned_by(&change.operation));
    let Some(plugin) = brought else {
        return Ok(None);
    };
    let going = recorded(ctx, plugin).map_err(|why| {
        let remedy = Remedy::new(RESTORED);
        Box::new(super::unread(at, Unread { why, remedy }))
    })?;
    if let Some(going) = &going {
        keys::taken(ctx, going)?;
    }
    Ok(going)
}

/// What `reversal` came to once the keys of `keyless` were stopped: each service of it still
/// installed that is without one said, beneath the refusal where the reversal did not get
/// through, and otherwise where its containers did not come `off`.
///
/// # Errors
///
/// What `reversal` was refused with.
pub(super) fn unkeyed(
    ctx: &Ctx,
    (keyless, off): (Option<&Installed>, bool),
    reversal: Result<Reversal, Box<Problem>>,
) -> Result<Reversal, Box<Problem>> {
    let Some(going) = keyless else {
        return reversal;
    };
    let mut reversal = reversal.map_err(|why| keys::unkeyed(ctx, going, why))?;
    if !off {
        reversal.noted.extend(keys::standing(ctx, going));
    }
    Ok(reversal)
}

/// What is said of `going`, whose containers come off.
pub(super) fn noted(going: &Installed) -> Noted {
    Noted {
        target: going.plugin.clone(),
        because: format!(
            "its containers come off the machine, since the secret made for them goes back; {} \
             plugin remove {} takes the rest of it away",
            crate::PRODUCT,
            going.plugin
        ),
    }
}

/// Take the containers of the plugin `reading` found off for putting back `at`, saying so
/// first, where they stand: what is said of them, or what is left where they stayed.
pub(super) async fn off(
    ctx: &Ctx,
    reading: &Reading,
    (at, stack, containers): (&str, &Path, Containers),
) -> (Option<Noted>, Vec<Left>) {
    let Some(going) = reading
        .going
        .as_ref()
        .filter(|_| containers == Containers::Standing)
    else {
        return (None, Vec::new());
    };
    ctx.narrator
        .say(&format!(
            "putting back {at} takes the containers of {} off the machine",
            going.plugin
        ))
        .await;
    if containers_off(ctx, going, stack).await {
        (Some(noted(going)), Vec::new())
    } else {
        (None, vec![still_running(&going.plugin)])
    }
}

/// What `reversal` came to, once every file of the plugin `reading` found still there holds
/// nothing that went back, with what became of its containers and each file that may still
/// hold it: said beneath the refusal where the reversal did not get through.
///
/// # Errors
///
/// What `reversal` was refused with.
pub(super) fn settled(
    ctx: &Ctx,
    reading: &Reading,
    (off, mut left): (Option<Noted>, Vec<Left>),
    returned: &Returned,
    reversal: Result<Reversal, Box<Problem>>,
) -> Result<Reversal, Box<Problem>> {
    let uncleared = reading
        .going
        .as_ref()
        .map(|going| crate::settings::files::cleared(ctx, going, &returned.files))
        .unwrap_or_default();
    left.extend(
        returned
            .failed
            .iter()
            .chain(&uncleared)
            .map(|(path, why)| Left {
                target: path.display().to_string(),
                because: format!("a credential this run wrote may still stand there: {why}"),
            }),
    );
    left.extend(reading.unread.iter().map(|why| Left {
        target: "what is installed".to_owned(),
        because: why.clone(),
    }));
    match reversal {
        Ok(mut reversal) => {
            reversal.noted.extend(off);
            reversal.left.extend(left);
            Ok(reversal)
        }
        Err(problem) => {
            let said: Vec<String> = problem
                .detail
                .iter()
                .cloned()
                .chain(off.map(|one| format!("{}: {}", one.target, one.because)))
                .chain(
                    left.iter()
                        .map(|one| format!("{}: {}", one.target, one.because)),
                )
                .collect();
            if said.is_empty() {
                return Err(problem);
            }
            Err(Box::new(problem.with_detail(said.join("; "))))
        }
    }
}
