//! What a proof owed a service that did not hold leaves on that service: kept in the record
//! of what is installed until the proofs it names are asked again and hold, or the service
//! is removed.

use serde::{Deserialize, Serialize};

use super::super::{Proving, Verdict};
use super::Installed;

/// What a proof owed a service that did not hold left on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginMark")]
pub struct Mark {
    /// The service it is on.
    pub service: String,
    /// The plugin that service is of, whose proofs are asked again by its name.
    ///
    /// The operator's alone, as the proofs it names are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    /// Whether it was stopped again, or left running and why.
    pub stands: Stands,
    /// Each proof owed it that did not hold, with what asking it came to: at least one.
    ///
    /// The operator's alone, by the per-run token or the operator's session: absent to every
    /// other credential, which is not that none failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proofs: Option<Vec<MarkedProof>>,
}

/// Where a marked service was left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "is", rename_all = "kebab-case")]
#[schemars(rename = "PluginMarkStands")]
pub enum Stands {
    /// Stopped again.
    Stopped,
    /// Still running, because it could not be stopped again.
    Running {
        /// Why it could not be stopped.
        ///
        /// The operator's alone, as the proofs a mark names are: absent to every other
        /// credential, which is not that there was no reason.
        #[serde(skip_serializing_if = "Option::is_none")]
        because: Option<String>,
    },
}

/// One proof a mark names, with what asking it came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginMarkedProof")]
pub struct MarkedProof {
    /// The proof's id.
    pub proof: String,
    /// What it establishes, in one line.
    pub establishes: String,
    /// Which of the plugin's services it asks.
    pub of: String,
    /// What asking it came to.
    pub came_to: Verdict,
    /// The last lines the service it asks wrote, where asking it established nothing; the
    /// operator's alone, and absent to every other credential.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<String>,
}

/// Every mark `installed` carries, those on a service left running first, then by service.
#[must_use]
pub fn marks(installed: &[Installed]) -> Vec<Mark> {
    let mut marks: Vec<Mark> = installed
        .iter()
        .flat_map(|one| {
            one.marked.iter().cloned().map(|mark| Mark {
                plugin: Some(one.plugin.clone()),
                ..mark
            })
        })
        .collect();
    marks.sort_by_key(|mark| (matches!(mark.stands, Stands::Stopped), mark.service.clone()));
    marks
}

/// Each core capability a service a mark is on fills, or a service of its plugin fronting
/// it, among `installed`, in name order.
#[must_use]
pub fn stalled(installed: &[Installed]) -> Vec<String> {
    let mut stalled: Vec<String> = installed
        .iter()
        .flat_map(|one| {
            let marked: Vec<&str> = one
                .marked
                .iter()
                .map(|mark| mark.service.as_str())
                .collect();
            one.services
                .iter()
                .filter(move |placed| {
                    marked.contains(&placed.service.as_str())
                        || placed
                            .fronts
                            .as_deref()
                            .is_some_and(|fronted| marked.contains(&fronted))
                })
                .flat_map(|placed| placed.provides.iter().cloned())
        })
        .collect();
    stalled.sort();
    stalled.dedup();
    stalled
}

/// Each of `marks` as a credential other than the operator's is told it: the service and
/// how it stands, without its plugin, the proofs it names or why it could not be stopped.
#[must_use]
pub fn undetailed(marks: Vec<Mark>) -> Vec<Mark> {
    marks
        .into_iter()
        .map(|mark| Mark {
            service: mark.service,
            plugin: None,
            stands: match mark.stands {
                Stands::Running { .. } => Stands::Running { because: None },
                Stands::Stopped => Stands::Stopped,
            },
            proofs: None,
        })
        .collect()
}

impl MarkedProof {
    /// `proving` as a mark names it, where it was asked of one of the plugin's services.
    #[must_use]
    pub fn of(proving: &Proving) -> Option<Self> {
        Some(Self {
            proof: proving.proof.clone(),
            establishes: proving.establishes.clone(),
            of: proving.of.clone()?,
            came_to: proving.came_to.clone()?,
            said: proving.said.clone(),
        })
    }
}

impl Installed {
    /// `marks` put on their services, each in place of the mark that service carried.
    pub fn mark(&mut self, marks: Vec<Mark>) {
        self.marked
            .retain(|held| !marks.iter().any(|one| one.service == held.service));
        self.marked.extend(marks);
        self.marked
            .sort_by(|one, other| one.service.cmp(&other.service));
    }

    /// Each mark cleared whose every proof is owed no longer, which is a proof asked again
    /// that held.
    pub fn unmark_paid(&mut self) {
        let owed = &self.owed;
        self.marked.retain(|mark| {
            mark.proofs
                .iter()
                .flatten()
                .any(|one| owed.contains(&one.proof))
        });
    }

    /// The record as a credential other than the operator's is told it: each mark without
    /// the proofs it names or why its service could not be stopped.
    #[must_use]
    pub fn undetailed(mut self) -> Self {
        self.marked = undetailed(self.marked);
        self
    }

    /// Each mark it carries on one of `services`.
    #[must_use]
    pub fn marks_on(&self, services: &[String]) -> Vec<Mark> {
        self.marked
            .iter()
            .filter(|mark| services.contains(&mark.service))
            .cloned()
            .collect()
    }

    /// Each mark of a service left running among `stopped`, services found stopped, made
    /// that of a service stopped again with the proofs it named; whether any was.
    pub fn stopped_again(&mut self, stopped: &[String]) -> bool {
        let mut changed = false;
        for mark in &mut self.marked {
            if matches!(mark.stands, Stands::Running { .. }) && stopped.contains(&mark.service) {
                mark.stands = Stands::Stopped;
                changed = true;
            }
        }
        changed
    }

    /// Each service of it a mark is on that was left running.
    #[must_use]
    pub fn left_running(&self) -> Vec<String> {
        self.marked
            .iter()
            .filter(|mark| matches!(mark.stands, Stands::Running { .. }))
            .map(|mark| mark.service.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests;
