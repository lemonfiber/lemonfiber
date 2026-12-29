//! Taking over a setup that was already on this machine.
//!
//! The acting half of migration, and the only part of it that writes anything. What it
//! writes is one line of lemonfiber's own configuration — the Compose project it
//! manages — and one archive of the setup it is about to take over. It starts nothing,
//! stops nothing, moves nothing, and deletes nothing, so a run that fails or is
//! abandoned leaves the operator exactly the stack they had.
//!
//! The archive comes first, and is the reason this can refuse rather than only
//! write. It covers the existing setup's own host paths, because lemonfiber's layout
//! holds nothing worth protecting until the takeover has happened — and it is taken
//! before the project key is recorded, so a capture that fails leaves nothing written
//! and nothing claimed.
//!
//! Two things stop it, and they are the reason it exists as an act rather than a
//! setting. A database that has been through a **later** version than lemonfiber pins
//! cannot be opened by the older one, so adopting is refused outright — the attempt is
//! what damages it. Data older than a service of ours takes, or of a version nothing says,
//! is not taken over either. A database an **earlier** version wrote will be upgraded on first
//! start, which nothing walks back, so adopting names the services it would happen to
//! and the paths their data sits in, and will not proceed until the operator confirms.

use std::path::PathBuf;

use crate::config::{store, PROJECT_KEY};
use crate::error::codes::backup::NOTHING_TO_KEEP;
use crate::error::{Diagnose, Problem};
use crate::model::{AdoptReport, CarryingReport, MigrationReport};
use crate::reconfigure::Stance;

use super::Ctx;

/// Take over the setup already here, or say why that cannot happen.
///
/// # Errors
///
/// Where there is nowhere configured to record the answer, or it cannot be written.
pub async fn adopt(
    ctx: &Ctx,
    survey: &MigrationReport,
    mounts: &[String],
    confirmed: bool,
) -> Result<AdoptReport, Box<Problem>> {
    let Some(project) = crate::migration::one_setup(survey) else {
        return Ok(nothing(survey));
    };

    let refused: Vec<String> = survey
        .carrying
        .iter()
        .filter(|service| service.refused)
        .map(|service| format!("{} is not taken over: {}", service.service, service.because))
        .collect();
    if !refused.is_empty() {
        return Ok(AdoptReport {
            project: Some(project),
            stance: Stance::Blocked,
            refusal: Some(format!(
                "{}. Nothing was changed, and that setup is left as it is",
                refused.join(". ")
            )),
            ..AdoptReport::default()
        });
    }

    let upgrades: Vec<CarryingReport> = survey
        .carrying
        .iter()
        .filter(|service| service.backup_first)
        .cloned()
        .collect();

    if !confirmed {
        return Ok(AdoptReport {
            project: Some(project.clone()),
            upgrades,
            back_up: mounts.to_vec(),
            stance: Stance::Pending,
            ..AdoptReport::default()
        });
    }

    // Resolved before the capture rather than after it, so a run with nowhere to
    // record its answer refuses without first spending the time and the disk on an
    // archive for a takeover that was never going to happen.
    let path = path(ctx).ok_or_else(|| Box::new(store::Failure::Nowhere.problem()))?;

    let (backed_up, not_backed_up) = kept(ctx, &project, mounts).await?;

    store::set(&path, PROJECT_KEY, &project).map_err(|failure| Box::new(failure.problem()))?;

    Ok(AdoptReport {
        project: Some(project),
        stance: Stance::Applied,
        upgrades,
        back_up: mounts.to_vec(),
        backed_up,
        not_backed_up,
        ..AdoptReport::default()
    })
}

/// Capture the setup about to be taken over, and say where it was written and which of
/// `mounts` held no file to copy.
///
/// Nothing is captured where the setup mounts nothing, or nothing it mounts holds a file:
/// an empty archive filed as a backup would read as protection that was never there.
///
/// Where there is something, a failure to capture it fails the adoption. That is the
/// whole point of taking it — an operator who is told their configuration was
/// protected, and finds later that it was not, is worse off than one who was refused.
async fn kept(
    ctx: &Ctx,
    project: &str,
    mounts: &[String],
) -> Result<(Option<PathBuf>, Vec<String>), Box<Problem>> {
    if mounts.is_empty() {
        return Ok((None, Vec::new()));
    }
    match super::backup::existing(ctx, project, mounts).await {
        Ok(report) => Ok((Some(report.path), report.missing)),
        Err(problem) if problem.code == NOTHING_TO_KEEP => Ok((None, mounts.to_vec())),
        Err(problem) => Err(problem),
    }
}

/// What is answered where there is no one setup to take over.
fn nothing(survey: &MigrationReport) -> AdoptReport {
    let refused = if survey.read {
        "there is no single setup here holding services lemonfiber runs, so there is \
         nothing to take over — name what you meant, or stand a stack up instead"
    } else {
        "what is on this machine could not be read, and adopting a setup that could not \
         be looked at would be standing over whatever is actually there"
    };
    AdoptReport {
        stance: Stance::Blocked,
        refusal: Some(refused.to_owned()),
        ..AdoptReport::default()
    }
}

/// Where the answer is recorded.
fn path(ctx: &Ctx) -> Option<std::path::PathBuf> {
    ctx.settings.env_file.clone()
}

#[cfg(test)]
mod tests;
