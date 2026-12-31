//! An act that held exits as a failure where a step after it did not come through, so a script
//! does not go on as though everything followed.

use super::super::{settled, shown, FAILURE};
use super::{lifecycle, success};
use lemonfiber_core::app::putting_back::Reversal;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{ResetReport, SettingsReport, Unsettled};
use lemonfiber_core::plugin::Installs;

/// The one step left, where `left`.
fn steps(left: bool) -> Vec<Unsettled> {
    let step = Unsettled {
        step: "The proxy's routes".to_owned(),
        why: "it did not answer".to_owned(),
        remedy: lemonfiber_error::Remedy::new("Try it again"),
    };
    left.then_some(step).into_iter().collect()
}

#[test]
fn every_act_a_step_did_not_follow_is_a_failure_and_the_same_act_without_one_is_not() {
    let acts: [fn(Vec<Unsettled>) -> Outcome; 5] = [
        |unsettled| {
            Outcome::Undo(Reversal {
                unsettled,
                ..Reversal::default()
            })
        },
        |unsettled| {
            Outcome::Plugins(Installs {
                unsettled,
                watched: None,
                ..Installs::default()
            })
        },
        |unsettled| {
            let mut report = lifecycle(Some(0));
            report.unsettled = unsettled;
            Outcome::from(report)
        },
        |unsettled| {
            Outcome::Reset(ResetReport {
                confirmed: true,
                unsettled,
                watched: None,
                ..ResetReport::default()
            })
        },
        |unsettled| {
            Outcome::Settings(SettingsReport {
                settings: Vec::new(),
                secrets: Vec::new(),
                change: None,
                entered: None,
                waiting: Vec::new(),
                rehearsed: false,
                unvetted: None,
                guards: Vec::new(),
                unsettled,
                watched: None,
            })
        },
        |unsettled| {
            let left = (None, lemonfiber_core::model::FirstStart::default());
            let updated = lemonfiber_core::update::State::Updated;
            Outcome::from(super::changes::a_run(updated, left, unsettled))
        },
    ];
    for (at, act) in acts.into_iter().enumerate() {
        assert_eq!(shown(settled(&act(steps(false)))), success(), "{at}");
        assert_eq!(
            shown(settled(&act(steps(true)))),
            shown(std::process::ExitCode::from(FAILURE)),
            "{at}"
        );
    }
}
