//! A member's answer in the household's words.
//!
//! The reads a member may make answer the operator too, and the operator is owed the
//! whole of each. A member is owed what the same reading says about them, with every
//! obstacle worded by its code for the household and nothing written for the operator:
//! the operator's notes, the caution about what a limit is, a request's size, and where a
//! refusal was passed on to. Each obstacle's words come from
//! [`crate::error::household`], the one place a member's wording is chosen, and a fault of
//! the stack among them is answered beside the outcome, since its words say the operator
//! has been told.

use crate::app::Outcome;
use crate::error::household::{Obstacle, Words};
use crate::error::Code;
use crate::model::{
    Episode, Held, HeldReport, HouseholdMember, HouseholdReport, MemberRequest, PartWayReport,
    PlayReport, PlayingReport, Season, Title, TitleReport, TunedReport,
};

/// An outcome in the household's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// The outcome as the member is answered with it.
    pub outcome: Outcome,
    /// The code of the first fault of the stack it says is in the way; none where it says
    /// none is.
    pub fault: Option<Code>,
}

impl Outcome {
    /// The outcome as a household member's session is answered with it, and the fault of
    /// the stack it tells them of.
    ///
    /// An outcome no member's read or action answers with is left as a key is answered
    /// with it: nothing a member is handed carries one.
    #[must_use]
    pub fn for_household(self) -> Told {
        let mut wording = Wording::default();
        let outcome = wording.outcome(self);
        Told {
            outcome,
            fault: wording.fault,
        }
    }
}

/// The wording of one answer, and the first fault of the stack met in it.
#[derive(Default)]
struct Wording {
    /// The code of that fault.
    fault: Option<Code>,
}

impl Wording {
    /// `outcome`, every obstacle in it worded for the household.
    fn outcome(&mut self, outcome: Outcome) -> Outcome {
        match outcome {
            Outcome::Household(report) => Outcome::Household(HouseholdReport {
                findings: self.obstacles(&report.findings),
                ..household(report)
            }),
            Outcome::Held(report) => Outcome::Held(HeldReport {
                findings: self.obstacles(&report.findings),
                holdings: report
                    .holdings
                    .into_iter()
                    .map(|one| self.held(one))
                    .collect(),
                ..report
            }),
            Outcome::Playing(report) => Outcome::Playing(PlayingReport {
                findings: self.obstacles(&report.findings),
                ..report
            }),
            Outcome::Title(report) => Outcome::Title(TitleReport {
                title: report.title.map(|one| self.title(one)),
                ..report
            }),
            Outcome::PartWay(report) => Outcome::PartWay(PartWayReport {
                findings: self.obstacles(&report.findings),
                part_way: report
                    .part_way
                    .into_iter()
                    .map(|mut one| {
                        one.held = self.held(one.held);
                        one
                    })
                    .collect(),
                ..report
            }),
            Outcome::Tuned(report) => Outcome::Tuned(TunedReport {
                unlocated: report.unlocated.as_ref().map(|one| self.obstacle(one)),
                ..report
            }),
            Outcome::Play(report) => Outcome::Play(PlayReport {
                unlocated: report.unlocated.as_ref().map(|one| self.obstacle(one)),
                ..report
            }),
            other => other.for_a_key(),
        }
    }

    /// `obstacle`, worded for the household.
    fn obstacle(&mut self, obstacle: &Obstacle) -> Obstacle {
        if self.fault.is_none() && Words::of(obstacle.code).told {
            self.fault = Some(obstacle.code);
        }
        obstacle.spoken()
    }

    /// Every obstacle, worded for the household.
    fn obstacles(&mut self, findings: &[Obstacle]) -> Vec<Obstacle> {
        findings.iter().map(|one| self.obstacle(one)).collect()
    }

    /// One title on a shelf, with why it is not located worded for the household.
    fn held(&mut self, mut held: Held) -> Held {
        held.at.unlocated = held.at.unlocated.as_ref().map(|one| self.obstacle(one));
        held
    }

    /// A title and every episode in it, worded for the household.
    fn title(&mut self, title: Title) -> Title {
        Title {
            held: self.held(title.held),
            seasons: title
                .seasons
                .into_iter()
                .map(|season| Season {
                    episodes: season
                        .episodes
                        .into_iter()
                        .map(|episode| Episode {
                            held: self.held(episode.held),
                            ..episode
                        })
                        .collect(),
                    ..season
                })
                .collect(),
            ..title
        }
    }
}

/// The household as a member reads it: their own row, with nothing written for the
/// operator.
fn household(report: HouseholdReport) -> HouseholdReport {
    HouseholdReport {
        members: report.members.into_iter().map(member).collect(),
        noted: Vec::new(),
        filtering: None,
        restored: None,
        signs_in_itself: None,
        ..report
    }
}

/// One member's row as they read it, with no size, nowhere a refusal was passed on to and
/// nothing of how they get in.
fn member(member: HouseholdMember) -> HouseholdMember {
    HouseholdMember {
        requests: member
            .requests
            .into_iter()
            .map(|request| MemberRequest {
                estimate: None,
                also_asked: Vec::new(),
                refused: request.refused.map(|mut refused| {
                    refused.told = None;
                    refused
                }),
                ..request
            })
            .collect(),
        entry: crate::model::MemberEntry::default(),
        ..member
    }
}

#[cfg(test)]
mod tests;
