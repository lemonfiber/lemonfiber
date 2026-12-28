//! What ending a credential's grant, and giving it again, does to a service that mounts a data
//! location that is not there.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::support::{refused, Recording, Reporting};

use super::changing::{running, Machine};
use super::granting::{granting_on, handed, newest, reader, recorded, CROSSING};
use crate::app::plugins::granting;
use crate::app::putting_back::undo;
use crate::error::codes::life::NO_DATA_LOCATION;
use crate::instant::Instant;
use crate::plugin::Grant;
use crate::ports::filesystem::Presence;
use crate::test_support::a_grant as the_grant;

/// A machine whose reader, holding `granted`, mounts a data location that is not there, and
/// whose worker mounts none; both run.
fn away(name: &str, granted: Vec<Grant>) -> Machine {
    let mut installed = reader(granted);
    for placed in &mut installed.services {
        placed.takes_data = placed.service == "reader";
    }
    let mut machine = granting_on(name, installed, running(&["reader", "reader-worker"]));
    machine.ctx.settings.data_root = Some(PathBuf::from("/Volumes/media"));
    machine.ctx.seams.volume = Arc::new(Drive::settling(vec![Presence::Gone]));
    machine
}

/// Whether `machine` was told to `verb` the service `named`.
fn told(machine: &Machine, verb: &str, named: &str) -> bool {
    machine
        .runner
        .seen()
        .iter()
        .any(|argv| argv.iter().any(|word| word == verb) && argv.iter().any(|word| word == named))
}

/// Whether the reader's secrets file still holds the credential.
fn holds_it(file: &std::path::Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|text| text.contains("series-key"))
}

#[tokio::test]
async fn a_revoke_ends_the_grant_and_leaves_what_it_cannot_start_again_stopped() {
    let machine = away("away-revoked", vec![the_grant()]);
    let file = handed(&machine);
    let read = granting::revoke(&machine.ctx, "reader", CROSSING, None).await;
    let agreement = read.map(|(read, _)| read.agreement).unwrap_or_default();

    let ended = granting::revoke(&machine.ctx, "reader", CROSSING, Some(&agreement)).await;

    let said = ended
        .ok()
        .filter(|(ended, _)| ended.ended)
        .and_then(|(ended, _)| ended.unrestarted)
        .unwrap_or_default();
    assert!(
        said.contains("reader: it is stopped, and stays so"),
        "{said}"
    );
    assert!(said.contains("up --service reader starts it"), "{said}");
    assert!(recorded(&machine).is_empty());
    assert!(!holds_it(&file));
    assert!(told(&machine, "stop", "reader"));
    assert!(!told(&machine, "up", "reader"));
    assert!(told(&machine, "up", "reader-worker"));
    assert!(!told(&machine, "stop", "reader-worker"));
}

#[tokio::test]
async fn an_undone_grant_is_never_refused_and_leaves_its_reader_stopped() {
    let machine = away("away-grant-undone", vec![the_grant()]);
    let file = handed(&machine);
    let at = Instant::from_seconds(2);
    let written = granting::journalled(&machine.ctx, "reader", &[], &[the_grant()], at);
    assert!(written.is_ok());

    let undone = undo(&machine.ctx, Some(at)).await;

    assert!(
        undone.as_ref().is_ok_and(|undone| undone
            .noted
            .iter()
            .any(|one| one.target == "reader" && one.because.contains("stays so"))),
        "{undone:?}"
    );
    assert!(recorded(&machine).is_empty());
    assert!(!holds_it(&file));
    assert!(told(&machine, "stop", "reader"));
    assert!(!told(&machine, "up", "reader"));
}

#[tokio::test]
async fn an_undone_revoke_is_refused_before_the_credential_crosses_again() {
    let machine = away("away-revoke-undone", vec![the_grant()]);
    let file = handed(&machine);
    let read = granting::revoke(&machine.ctx, "reader", CROSSING, None).await;
    let agreement = read.map(|(read, _)| read.agreement).unwrap_or_default();
    let ended = granting::revoke(&machine.ctx, "reader", CROSSING, Some(&agreement)).await;
    assert!(ended.is_ok_and(|(ended, _)| ended.ended));

    let rehearsed = undo(&machine.ctx.clone().rehearsing(), Some(newest(&machine))).await;
    let refused = undo(&machine.ctx, Some(newest(&machine))).await.err();

    assert!(rehearsed.is_ok_and(|rehearsed| rehearsed
        .noted
        .iter()
        .any(|one| one.because.contains("a real run would put nothing back"))));
    assert_eq!(refused.map(|refused| refused.code), Some(NO_DATA_LOCATION));
    assert!(recorded(&machine).is_empty());
    assert!(!holds_it(&file));
}

/// A service that is stopped already is not stopped again, and one that will not stop is said
/// to run on.
#[tokio::test]
async fn what_is_stopped_already_stays_so_and_what_will_not_stop_is_said() {
    let mut machine = away("away-left", vec![the_grant()]);
    let services = ["reader".to_owned(), "reader-worker".to_owned()];

    let (starting, down) =
        crate::settings::left_stopped(&machine.ctx, &services, &services[..1]).await;
    assert_eq!(starting, ["reader-worker"]);
    assert!(
        matches!(down.as_slice(), [(service, why)] if service == "reader"
            && why.contains("stays so")),
        "{down:?}"
    );
    assert!(machine.runner.seen().is_empty());

    machine.ctx.seams.runner = Arc::new(Recording::answering(Ok(refused("it is busy"))));
    let (starting, down) = crate::settings::left_stopped(&machine.ctx, &services, &[]).await;
    assert_eq!(starting, ["reader-worker"]);
    assert!(
        matches!(down.as_slice(), [(service, why)] if service == "reader"
            && why.contains("it could not be stopped") && why.contains("it is busy")),
        "{down:?}"
    );
}

/// A credential whose reader could not start again to take it up is not replaced, and the one
/// that is held stays.
#[tokio::test]
async fn a_credential_is_not_replaced_where_its_reader_could_not_start_again() {
    let machine = away("away-rotated", vec![the_grant()]);
    let file = handed(&machine);
    let asked = crate::app::Asking::Rotate {
        credential: CROSSING.to_owned(),
        agreement: None,
    };

    let answered = crate::app::credentials::credentials(&machine.ctx, asked).await;

    let rotated = answered.ok().and_then(|inventory| inventory.rotated);
    assert!(
        rotated.as_ref().is_some_and(|one| matches!(&one.settled,
            crate::credential::Settled::Refused { detail }
                if detail.contains("/Volumes/media is not there")
                    && detail.contains("Nothing was replaced"))),
        "{rotated:?}"
    );
    assert!(holds_it(&file));
    assert!(
        machine.runner.seen().is_empty(),
        "{:?}",
        machine.runner.seen()
    );
}

/// Where the engine does not say what runs, nothing is started again and why is said.
#[tokio::test]
async fn what_cannot_be_seen_to_run_is_not_started_again() {
    let mut machine = away("away-unseen", vec![the_grant()]);
    machine.ctx.seams.engine = Arc::new(Reporting::default());
    let services = ["reader".to_owned()];

    let given = crate::settings::restarted_where_running(&machine.ctx, &services).await;
    let ended = crate::settings::restarted_or_left_stopped(&machine.ctx, &services).await;

    assert!(given.is_some());
    assert_eq!(given, ended);
    assert!(
        machine.runner.seen().is_empty(),
        "{:?}",
        machine.runner.seen()
    );
}
