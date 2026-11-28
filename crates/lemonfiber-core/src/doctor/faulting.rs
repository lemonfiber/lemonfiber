//! Whether the household's searches and asks have been working, and why not where not.
//!
//! The operator's half of a member told only that asking is not working right now: each
//! cause the core kept when it answered a member that way, by the code the registry
//! declares for it, the sentence that code carries, how many times and when last. Nothing
//! else about the failure was kept, so nothing else is said.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::{Problem, Remedy};
use crate::instant::Instant;
use crate::ports::FileSystem;
use crate::wishing::fault::{Cause, Faults, Kept};

/// The name this check and anything answering it share.
const CHECK: &str = "services.household-asking";

/// The heading an operator reads this under.
const TITLE: &str = "Whether the household's searches and asks work";

/// How far back a cause kept is still reported, in seconds: one day.
const WITHIN: u64 = 86_400;

/// Reports every cause a member's search or ask was not working for in the last day.
pub struct FaultingCheck {
    /// What the record is read through.
    filesystem: Arc<dyn FileSystem>,
    /// Where the causes are kept, absent where nothing is configured to keep them.
    kept: Option<PathBuf>,
    /// The moment the check reads them at.
    now: Instant,
}

impl FaultingCheck {
    /// A check reading the causes kept at `kept` through `filesystem`, at `now`.
    #[must_use]
    pub(crate) const fn new(
        filesystem: Arc<dyn FileSystem>,
        kept: Option<PathBuf>,
        now: Instant,
    ) -> Self {
        Self {
            filesystem,
            kept,
            now,
        }
    }
}

#[async_trait]
impl Check for FaultingCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        ran(self).await
    }
}

/// The one finding: what the causes kept at the check's path come to at its moment.
async fn ran(check: &FaultingCheck) -> Vec<Finding> {
    let faults = match &check.kept {
        Some(path) => check
            .filesystem
            .read(path)
            .await
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default(),
        None => Faults::new(),
    };
    vec![Finding::in_category(
        Category::Services,
        CHECK,
        TITLE,
        verdict(&faults, check.now),
    )]
}

/// Every cause kept within the last day of `now`, the most recent first, and what they
/// are worth to whoever runs the house.
fn verdict(faults: &Faults, now: Instant) -> Verdict {
    let mut recent: Vec<(Cause, Kept)> = Cause::EVERY
        .into_iter()
        .filter_map(|cause| {
            faults
                .get(cause.code().as_str())
                .filter(|kept| kept.last.seconds().saturating_add(WITHIN) > now.seconds())
                .map(|kept| (cause, *kept))
        })
        .collect();
    recent.sort_by_key(|(_, kept)| std::cmp::Reverse(kept.last));
    let Some((latest, _)) = recent.first() else {
        return Verdict::Pass {
            note: Some("no member was told asking isn't working in the last day".to_owned()),
        };
    };
    let times: u64 = recent.iter().map(|(_, kept)| kept.times).sum();
    let code = latest.code();
    let meaning = code.declaration().map_or("", |declared| declared.meaning());
    let remedy = code.declaration().map_or("", |declared| declared.remedy());
    let listed = recent
        .iter()
        .map(|(cause, kept)| said(*cause, *kept))
        .collect::<Vec<String>>()
        .join("; ");
    Verdict::Warn(
        Problem::new(
            code,
            format!(
                "A member was told asking isn't working {times} time{} in the last day",
                if times == 1 { "" } else { "s" }
            ),
            meaning,
            Remedy::new(remedy),
        )
        .with_detail(listed),
    )
}

/// One cause as the operator reads it: its code, how many times and when last, and the
/// sentence the registry declares for it.
fn said(cause: Cause, kept: Kept) -> String {
    let code = cause.code();
    let at = i64::try_from(kept.last.seconds())
        .ok()
        .and_then(|seconds| jiff::Timestamp::from_second(seconds).ok())
        .map_or_else(|| kept.last.seconds().to_string(), |at| at.to_string());
    format!(
        "{code} ({} time{}, last at {at}): {}",
        kept.times,
        if kept.times == 1 { "" } else { "s" },
        code.declaration().map_or("", |declared| declared.meaning())
    )
}

#[cfg(test)]
mod tests;
