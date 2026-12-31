//! Whether a part this build installs as a plugin still runs as the stack's own service,
//! each such part a move in place on offer, and whether a plugin is installed at another
//! copy than the one this build ships, each an update on offer.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::plugins::MoveOffered;
use crate::error::codes::plugin::MOVE_OFFERED;
use crate::error::{Problem, Remedy, State};

/// The name this check and anything answering it share.
pub(crate) const CHECK: &str = "services.move-offered";

/// The heading an operator reads this under.
const TITLE: &str = "Parts this release runs as plugins";

/// The reading of the update that shows each move and, confirmed, takes it.
pub(super) const UPDATE: &str = "lemonfiber update stack";

/// Where the moves on offer are read when the check runs.
#[async_trait]
pub trait Offers: Send + Sync {
    /// Each move in place on offer, and none where none is.
    ///
    /// # Errors
    ///
    /// `()` where what is installed cannot be read.
    async fn moves(&self) -> Result<Vec<MoveOffered>, ()>;
}

/// Names each part a move in place is on offer for and each plugin that is behind.
pub struct MovesCheck {
    /// Where the moves on offer are read.
    offers: Arc<dyn Offers>,
}

impl MovesCheck {
    /// A check naming the moves `offers` has on offer when it runs.
    #[must_use]
    pub fn new(offers: Arc<dyn Offers>) -> Self {
        Self { offers }
    }
}

#[async_trait]
impl Check for MovesCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            verdict(self.offers.moves().await),
        )]
    }
}

/// Pass where nothing is on offer, a warning naming each otherwise, and unverified
/// where what is installed cannot be read.
fn verdict(moves: Result<Vec<MoveOffered>, ()>) -> Verdict {
    let Ok(moves) = moves else {
        return Verdict::Unverified {
            reason: "the record of what is installed could not be read, so whether a move in \
                     place or an update of a plugin is on offer is not known"
                .to_owned(),
            remedy: Remedy::new("Read what is installed, which says why the record cannot be read")
                .with_detail("lemonfiber plugin installed"),
        };
    };
    if moves.is_empty() {
        return Verdict::Pass { note: None };
    }
    let (behind, unmoved): (Vec<MoveOffered>, Vec<MoveOffered>) =
        moves.into_iter().partition(|one| one.from.is_some());
    let withdrawn: Vec<String> = behind.iter().filter_map(mistrusted).collect();
    let problem = Problem::new(
        MOVE_OFFERED,
        summary(&unmoved, &behind),
        meaning(&unmoved, &behind),
        Remedy::new("Rehearse the update, which shows each of them, then confirm it")
            .with_detail(UPDATE.to_owned()),
    )
    .in_state(State::Guided);
    Verdict::Warn(if withdrawn.is_empty() {
        problem
    } else {
        problem.with_detail(withdrawn.join("\n"))
    })
}

/// What the finding says first: each part to move onto its plugin, then each plugin behind.
fn summary(unmoved: &[MoveOffered], behind: &[MoveOffered]) -> String {
    let moving: Vec<&str> = unmoved.iter().map(|one| one.plugin.as_str()).collect();
    let updating: Vec<String> = behind.iter().map(came_with).collect();
    [
        (!moving.is_empty())
            .then(|| format!("Moving {} onto its plugin is on offer", moving.join(", "))),
        (!updating.is_empty()).then(|| {
            format!(
                "Not yet at the copy this release ships: {}",
                updating.join(", ")
            )
        }),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<String>>()
    .join(". ")
}

/// What each kind of the two means for what runs now.
fn meaning(unmoved: &[MoveOffered], behind: &[MoveOffered]) -> String {
    let mut said = Vec::new();
    if !unmoved.is_empty() {
        said.push(
            "This release runs each part to be moved as a plugin, and this machine still runs it \
             as the stack's own service. It keeps running as it is until it is moved, and the \
             move keeps its container name, configuration, data and credentials.",
        );
    }
    if !behind.is_empty() {
        said.push(
            "A plugin installed from an earlier release keeps running as it is until the stack \
             is updated.",
        );
    }
    said.join(" ")
}

/// A plugin that is behind, with the release its copy came with where one is known.
fn came_with(one: &MoveOffered) -> String {
    match &one.shipped_in {
        Some(release) => format!("{} (from lemonfiber {release})", one.plugin),
        None => one.plugin.clone(),
    }
}

/// Why the copy `one` is installed at is not trusted any more, where it was withdrawn.
fn mistrusted(one: &MoveOffered) -> Option<String> {
    let why = one.withdrawn.as_ref()?;
    Some(format!(
        "{} is handed no credential until it is updated, because its copy was withdrawn: {why}",
        one.plugin
    ))
}

#[cfg(test)]
mod tests;
