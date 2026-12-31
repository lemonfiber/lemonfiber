//! What running the stack answers with, as each answer is written.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{
    FormsReport, RunHealth, RunReport, ScheduledService, StatusReport, VersionReport,
};
use lemonfiber_core::scheduled::kept::ScheduledRun;

use super::built::{
    a_removal, a_setup_part_way, a_shared_line, a_walk, an_update, plan, where_this_copy_stands,
};
use super::configured::the_configuration;
use super::started::a_start;
use super::watched::a_guard_that_stopped;

/// What running the stack answers with.
pub(crate) fn samples() -> Vec<Outcome> {
    let mut every = starting();
    every.extend(standing());
    every.extend(changing());
    every
}

/// What a start answers with, and what is read before one.
fn starting() -> Vec<Outcome> {
    vec![
        Outcome::Version(VersionReport {
            binary: "0.1.0".to_owned(),
            supported_schema: vec![1],
            stack: "0.1.0".to_owned(),
            compose: None,
            attestation_status: Some(lemonfiber_core::instant::Instant::from_seconds(
                1_760_316_344,
            )),
            changelog: lemonfiber_core::changelog::Notes::unread(),
        }),
        Outcome::Forms(FormsReport { forms: Vec::new() }),
        Outcome::Preview(lemonfiber_core::stack::closure::Plan {
            running: lemonfiber_core::stack::closure::Running::Read(vec!["sonarr".to_owned()]),
            ..plan()
        }),
        Outcome::from(a_start()),
    ]
}

/// How the stack is set, how it stands and what a scheduled run came to.
fn standing() -> Vec<Outcome> {
    vec![
        Outcome::Config(the_configuration()),
        Outcome::Status(StatusReport {
            forms: Vec::new(),
            active_forms: Vec::new(),
            filtered: Vec::new(),
            condition: lemonfiber_core::docker::Condition::Inactive,
            undeclared: Vec::new(),
            services: Vec::new(),
            owed: Vec::new(),
            since_restore: None,
            disturbs: lemonfiber_core::model::Disturbances::all(lemonfiber_core::app::PATIENCE),
            waiting: Vec::new(),
            marked: Vec::new(),
            nonconforming: Vec::new(),
            low: Vec::new(),
            scheduled: vec![a_scheduled_service()],
        }),
        Outcome::Ran(RunReport {
            service: "configarr".to_owned(),
            rehearsed: false,
            due: true,
            ran: Some(a_failed_run()),
            skipped: 1,
            held: Some("a run of it is still going".to_owned()),
        }),
    ]
}

/// What setting the stack up, minding it, moving it on and taking it away answer with.
fn changing() -> Vec<Outcome> {
    vec![
        Outcome::Wizard(a_setup_part_way()),
        Outcome::Watch(a_guard_that_stopped()),
        Outcome::Upkeep(lemonfiber_core::app::upkeep::UpkeepReport {
            line: Some(a_shared_line()),
            unread: Some("the download client would not answer".to_owned()),
            update: where_this_copy_stands(),
            rehearsed: true,
        }),
        Outcome::Walkthrough(a_walk()),
        // Every optional half filled, so the shape is compared whole: a version to
        // move to, one asked for, a command, a probe that answered, and the
        // sentence a downgrade is owed.
        Outcome::from(an_update()),
        Outcome::SelfUpdate(where_this_copy_stands()),
        Outcome::Uninstall(a_removal()),
    ]
}

/// A run that exited non-zero, with the lines it wrote last.
fn a_failed_run() -> ScheduledRun {
    ScheduledRun {
        started: lemonfiber_core::instant::Instant::from_seconds(1_759_400_000),
        ended: lemonfiber_core::instant::Instant::from_seconds(1_759_400_042),
        exit: Some(1),
        log: vec!["sync failed: the quality guide could not be reached".to_owned()],
    }
}

/// A run-and-exit service whose last run failed, every optional half filled.
fn a_scheduled_service() -> ScheduledService {
    let last = a_failed_run();
    ScheduledService {
        id: "configarr".to_owned(),
        name: "Configarr".to_owned(),
        running: false,
        fired: true,
        health: RunHealth::of(Some(&last)),
        last: Some(last),
        skipped: 2,
    }
}
