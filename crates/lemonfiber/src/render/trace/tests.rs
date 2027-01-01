use super::*;
use crate::render::fixtures::*;
use lemonfiber_core::model::{
    HouseholdMember, HouseholdReport, MemberAccess, MemberRequest, StuckEntry, StuckReport,
    TraceMoment, TraceReport, TraceStage,
};
use lemonfiber_core::rating::Rated;
use lemonfiber_core::trace::{
    Confidence, Coverage, HISTORY_HORIZON, Outcome as TraceOutcome, Part, Stage,
};

mod entered;
mod following;
mod household;
mod invited;
mod signing_in;
mod stuck;

#[test]
fn what_is_traced_is_said_as_its_own_report_and_nothing_else_is() {
    use lemonfiber_core::app::Outcome;
    use lemonfiber_core::model::{AutomationsReport, StuckReport};
    assert_eq!(
        super::traced(&Outcome::Stuck(StuckReport::default())).text(),
        super::stuck(&StuckReport::default()).text()
    );
    assert!(
        super::traced(&Outcome::Automations(AutomationsReport::default()))
            .text()
            .is_empty()
    );
}
