//! The mark a proof owed a service that did not hold leaves on it: kept in the record of
//! what is installed, carried by the status read, made that of a service stopped again once
//! a stop finds one left running stopped, and cleared once its proofs hold.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_ports::process::Output;

use super::changing::{asking, change, Machine};
use super::owing::{owing, unstoppable, SECRET};
use crate::app::Entered;
use crate::plugin::{Mark, MarkedProof, Stands, Verdict};
use crate::ports::docker::{Health, Lifecycle};

/// Every mark the record of what is installed keeps, read back as a restart reads it.
fn marks(machine: &Machine) -> Vec<Mark> {
    crate::app::plugins::read(&machine.ctx)
        .map(|register| crate::plugin::marks(register.installed()))
        .unwrap_or_default()
}

/// Whether `marks` is the one mark a refused `answers` proof leaves on the answering
/// service, standing as `stands` says.
fn refused(marks: &[Mark], stands: fn(&Stands) -> bool) -> bool {
    matches!(
        marks,
        [Mark { service, plugin: Some(_), stands: stood, proofs: Some(proofs) }]
            if service == "answering"
                && stands(stood)
                && matches!(
                    proofs.as_slice(),
                    [MarkedProof { proof, of, came_to: Verdict::Failed { .. }, .. }]
                        if proof == "answers" && of == "answering"
                )
    )
}

/// What entering the key on `machine` said it could not settle, where it said anything.
async fn entered(machine: &Machine) -> Option<String> {
    super::super::entering::entered(&machine.ctx, SECRET, &Entered::new("a-key".to_owned()))
        .await
        .ok()
        .and_then(|report| report.entered)
        .and_then(|one| one.unasked)
}

#[tokio::test]
async fn a_service_a_proof_stopped_again_is_marked_in_the_record_and_status_until_it_holds() {
    let mut machine = owing("marked", 503);
    assert_eq!(entered(&machine).await, None);

    let kept = marks(&machine);
    assert!(
        refused(&kept, |stood| *stood == Stands::Stopped),
        "{kept:?}"
    );
    let status = crate::app::engine::status(&machine.ctx, &[]).await;
    assert_eq!(status.map(|report| report.marked).ok(), Some(kept));

    machine.ctx = machine
        .ctx
        .clone()
        .with_http(Fake::always(Answer::reply(200, "{}")));
    let given = [("answering:region", Some("eu"))];
    let offer = change(asking(&machine.ctx, &given, None).await)
        .map(|one| one.agreement)
        .unwrap_or_default();
    assert!(change(asking(&machine.ctx, &given, Some(&offer)).await).is_some());
    assert_eq!(marks(&machine), Vec::new());
}

#[tokio::test]
async fn a_mark_a_proof_left_on_a_service_is_said_unkept_where_the_record_cannot_be_written() {
    let machine = owing("marked-unkept", 503);
    let record = machine.env.with_file_name(crate::config::paths::PLUGINS);
    let mut staging = record.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    assert!(std::fs::create_dir_all(record.with_file_name(staging).join("held")).is_ok());

    let unasked = entered(&machine).await;

    assert!(
        unasked.as_deref().is_some_and(|why| why.starts_with(
            "what the proofs came to could not be kept in the record of what is installed: "
        )),
        "{unasked:?}"
    );
    assert_eq!(marks(&machine), Vec::new());
}

#[tokio::test]
async fn a_service_left_running_is_marked_with_why_and_as_stopped_again_once_a_stop_finds_it_stopped(
) {
    let (mut machine, _) = unstoppable(
        "marked-running",
        Ok(Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "busy\n".to_owned(),
        }),
    );
    assert_eq!(entered(&machine).await, None);
    let running = |stood: &Stands| {
        *stood
            == Stands::Running {
                because: Some("the container engine would not stop it: busy".to_owned()),
            }
    };
    assert!(refused(&marks(&machine), running), "{:?}", marks(&machine));

    crate::app::plugins::marking::stopped(&machine.ctx).await;
    assert!(refused(&marks(&machine), running), "{:?}", marks(&machine));

    machine.ctx.seams.engine = Arc::new(Reporting::holding(
        &["answering"],
        Lifecycle::Exited,
        Health::None,
    ));
    crate::app::plugins::marking::stopped(&machine.ctx).await;
    assert!(
        refused(&marks(&machine), |stood| *stood == Stands::Stopped),
        "{:?}",
        marks(&machine)
    );
}

#[tokio::test]
async fn a_mark_left_running_stays_where_the_engine_or_the_record_cannot_be_read() {
    let (mut machine, _) = unstoppable(
        "marked-unread",
        Ok(Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "busy\n".to_owned(),
        }),
    );
    assert_eq!(entered(&machine).await, None);
    let before = marks(&machine);

    machine.ctx.seams.engine = Arc::new(Reporting::absent());
    crate::app::plugins::marking::stopped(&machine.ctx).await;
    assert_eq!(marks(&machine), before);

    let record = machine.env.with_file_name(crate::config::paths::PLUGINS);
    assert!(std::fs::write(&record, "{").is_ok());
    crate::app::plugins::marking::stopped(&machine.ctx).await;
    assert_eq!(std::fs::read_to_string(&record).ok().as_deref(), Some("{"));
}
