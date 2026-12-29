//! Stopping the services that read what a reversal writes, and starting them again.

use crate::error::Problem;
use crate::journal::Change;

use super::refused::cannot_succeed;
use super::{judged, Noted, Reversal};
use crate::app::Ctx;

/// Each of `stopping` stopped, and `run` judged again now that none of them can write over
/// what it wrote: a service may write its settings as it stops.
///
/// # Errors
///
/// Where one would not stop, or a change can no longer be put back.
pub(super) async fn halted(
    ctx: &Ctx,
    changes: &[Change],
    run: &[&Change],
    (at, stopping): (&str, &[String]),
) -> Result<(), Box<Problem>> {
    if stopping.is_empty() {
        return Ok(());
    }
    let named = stopping.join(", ");
    ctx.narrator
        .say(&format!(
            "putting back {at} stops {named} while it is written"
        ))
        .await;
    crate::settings::paused(ctx, stopping)
        .await
        .map_err(|why| Box::new(cannot_succeed(at, &named, &why)))?;
    judged(ctx, changes, run, at).map(drop)
}

/// What `put` came to once each of `stopped` runs again, with each running service whose
/// secrets file it wrote restarted; each that did not come up, or is not known to run on what
/// was written, named with what starts it. Where it is `ending` an access, a service whose data
/// location is not there is left stopped.
///
/// # Errors
///
/// What `put` was refused with.
pub(super) async fn brought_back(
    ctx: &Ctx,
    put: Result<(Reversal, Vec<String>), Box<Problem>>,
    (stopped, ending): (&[String], bool),
    noted: Vec<Noted>,
) -> Result<Reversal, Box<Problem>> {
    let readers = put
        .as_ref()
        .map_or(&[][..], |(_, readers)| readers.as_slice());
    let running = crate::settings::running(ctx, readers).await;
    let unseen: Vec<Noted> = running
        .as_ref()
        .err()
        .into_iter()
        .flat_map(|why| {
            readers
                .iter()
                .filter(|service| !stopped.contains(service))
                .map(|service| Noted {
                    because: format!("{service}: {}", crate::settings::unseen(service, why)),
                    target: service.clone(),
                })
        })
        .collect();
    let mut services = running.unwrap_or_default();
    services.retain(|service| !stopped.contains(service));
    services.extend(stopped.iter().cloned());
    let (services, away) = if ending {
        crate::settings::left_stopped(ctx, &services, stopped).await
    } else {
        (services, Vec::new())
    };
    let stopped: Vec<String> = stopped
        .iter()
        .filter(|service| services.contains(service))
        .cloned()
        .collect();
    let mut down: Vec<Noted> = away
        .into_iter()
        .map(|(service, why)| Noted {
            because: format!("{service}: {why}"),
            target: service,
        })
        .collect();
    if !services.is_empty() {
        let unrisen = crate::settings::resumed(ctx, &services, &stopped)
            .await
            .into_iter()
            .map(|(service, why)| Noted {
                because: format!("{service}: {}", crate::settings::unrisen(&service, &why)),
                target: service,
            });
        down.extend(unrisen);
    }
    match put {
        Ok((reversal, _)) => Ok(Reversal {
            noted: noted.into_iter().chain(down).chain(unseen).collect(),
            ..reversal
        }),
        Err(problem) if down.is_empty() => Err(problem),
        Err(problem) => {
            let said: Vec<String> = problem
                .detail
                .iter()
                .cloned()
                .chain(down.into_iter().map(|one| one.because))
                .collect();
            Err(Box::new(problem.with_detail(said.join("; "))))
        }
    }
}
