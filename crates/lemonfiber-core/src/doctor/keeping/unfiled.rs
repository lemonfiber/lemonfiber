//! Which credentials written in the environment file are not in force: those that could not be
//! moved to the secret store, and those that differ from what it holds.

use async_trait::async_trait;

use crate::app::Ctx;
use crate::config::store::Failure;
use crate::doctor::open_accounts::what_to_do;
use crate::doctor::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::cred::UNFILED;
use crate::error::{Diagnose as _, Problem, Remedy};
use crate::origin::Origin;
use crate::settings::typed::{differs, left_in, listed, taking, Stored};

/// The name this check reports against, and what the finding of each line that differs begins
/// with.
const CHECK: &str = "credentials.unfiled";

/// The heading an operator reads this under.
const TITLE: &str = "Credentials in the settings file";

/// Moves what the secret store does not hold, as every run does when it starts, and names what
/// stays.
pub(super) struct UnfiledCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl UnfiledCheck {
    /// A check of the environment file `ctx` reads.
    #[must_use]
    pub(super) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for UnfiledCheck {
    fn category(&self) -> Category {
        Category::Credentials
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        ran(&self.ctx)
    }
}

/// Each credential the settings file holds that is not in force, as findings, or that there is
/// none.
fn ran(ctx: &Ctx) -> Vec<Finding> {
    let moved = crate::settings::filing::credentials(ctx);
    let (differing, unmoved): (Vec<_>, Vec<_>) = left_in(ctx)
        .into_iter()
        .partition(|(_, stored)| *stored == Stored::Another);
    let mut found: Vec<(String, Verdict)> = differing
        .iter()
        .map(|(key, _)| {
            let check = format!("credentials.unfiled.{key}");
            (check, Verdict::Warn(passed_over(key)))
        })
        .collect();
    if found.is_empty() || moved.is_err() || !unmoved.is_empty() {
        found.push((CHECK.to_owned(), verdict(moved, &unmoved)));
    }
    found
        .into_iter()
        .map(|(check, verdict)| Finding::in_category(Category::Credentials, &check, TITLE, verdict))
        .collect()
}

/// What moving them came to, with `left` still in the file.
fn verdict(moved: Result<(), Failure>, left: &[(String, Stored)]) -> Verdict {
    match moved {
        Ok(()) if left.is_empty() => Verdict::Pass {
            note: Some("the settings file holds none".to_owned()),
        },
        Ok(()) => Verdict::Skipped {
            reason: format!("a rehearsal moves nothing, and leaves {}", listed(left)),
        },
        Err(failure) if left.is_empty() => {
            let problem = failure.problem();
            Verdict::Unverified {
                reason: format!(
                    "whether the settings file holds a credential is not known: {}",
                    problem.summary
                ),
                remedy: what_to_do(&problem),
            }
        }
        Err(failure) => Verdict::Warn(stayed(left, &failure)),
    }
}

/// What the operator is told of `left`, which `failure` kept in the file.
fn stayed(left: &[(String, Stored)], failure: &Failure) -> Problem {
    Problem::new(
        UNFILED,
        format!(
            "Written in the settings file, and not moved to the secret store: {}",
            listed(left)
        ),
        "lemonfiber reads credentials from its secret store alone, so a value that stands only in \
         the settings file is not in force. The next command moves it once nothing stands in the \
         way.",
        what_to_do(&failure.problem()),
    )
    .with_detail(failure.to_string())
}

/// What the operator is told of the line for `key`, which differs from what is stored.
fn passed_over(key: &str) -> Problem {
    Problem::new(
        UNFILED,
        differs(key),
        "lemonfiber reads credentials from its secret store alone, and does not replace one it \
         holds with one it finds in the settings file.",
        Remedy::new(
            "To use the one in the file, run this and enter it when it asks, and the line goes",
        )
        .with_detail(taking(key)),
    )
    .or_try(Remedy::new(
        "To keep the stored one, delete the line from the settings file",
    ))
}

#[cfg(test)]
mod tests;
