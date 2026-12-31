//! A restore over the account of somebody who changed their password since the backup.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::Answer;
use serde_json::json;

use super::super::told;
use super::{answered, bea, reading, unchanged, Household, Machine};
use crate::app::targets::identity;
use crate::model::HouseholdRestored;
use crate::ports::service::Member;
use crate::test_support::media;

/// Ada and Bea, who were in the household when the backup was made and are now.
fn both() -> Vec<Member> {
    let mut all = Household::new().then;
    all.truncate(2);
    all
}

/// What a restore came to for the people in the household where the media server says `changed` of
/// the passwords changed since the backup, the machine, and what it heard.
async fn restored(name: &str, changed: Answer) -> (HouseholdRestored, Machine, Arc<Heard>) {
    let told = [both(), both(), both()].map(|all| answered(&all)).to_vec();
    let mut machine = Machine::recording(name, told, (false, changed));
    let heard = Arc::new(Heard::default());
    machine.ctx.narrator = heard.clone();
    let done = machine.restored().await.household;
    (done, machine, heard)
}

/// Bea changed her password since: the one of the backup opens her account again, so she is named
/// to the operator, in the answer and the reading of the household alone, until she chooses another.
#[tokio::test(start_paused = true)]
async fn whoever_changed_their_password_since_is_named_until_they_choose_another() {
    let changed = json!({ "reaches_back": true, "changed": [{ "member": "b8e4", "at": null }] });
    let (done, machine, heard) = restored("restored-older", media::answered(&changed)).await;

    assert_eq!(done.older_password, ["Bea"]);
    assert_eq!(done.older_password_untold, None);
    let said = done.household_noted.iter().find(|one| one.target == "Bea");
    assert!(said.is_some_and(|one| one.because.why().contains("lemonfiber reissue Bea")));
    assert!(machine.asked("suspend").is_empty() && machine.asked("withdraw").is_empty());

    assert!(!heard.said().join(" ").contains("Bea"));
    let journal = machine
        .ctx
        .archives
        .as_ref()
        .map(|kept| kept.paths.journal());
    let journal = journal.and_then(|at| std::fs::read_to_string(at).ok());
    assert!(!journal.unwrap_or_default().contains("Bea"));

    let read = reading(&machine.ctx, Some(&both())).map(|one| one.older_password);
    assert_eq!(read, Some(vec!["Bea".to_owned()]));
    let mut without_one = both();
    without_one.retain(|one| one.id != bea().id);
    assert_eq!(reading(&machine.ctx, Some(&without_one)), None);
    assert_eq!(asked_again(&machine).await, None, "she chose another since");
}

/// What still stands of the restore, the media server being asked who chose another password.
async fn asked_again(machine: &Machine) -> Option<Vec<String>> {
    let manifest = machine.ctx.stack.manifest().ok();
    let manifest = manifest.unwrap_or_else(|| unreachable!("the stack has a manifest"));
    let server = identity(&machine.ctx, &manifest).await;
    let server = server.unwrap_or_else(|| unreachable!("the media server is installed"));
    let read = told(&machine.ctx, server.as_ref(), &both()).await;
    read.map(|one| one.older_password)
}

/// A record that cannot be read names nobody and says so, and one that reaches back and names
/// nobody says nothing.
#[tokio::test(start_paused = true)]
async fn what_the_record_cannot_tell_is_said_and_never_taken_for_nobody() {
    let (done, machine, _) = restored("restored-older-untold", media::refusing()).await;
    assert!(done.older_password.is_empty());
    let untold = done.older_password_untold.unwrap_or_default();
    assert!(untold.contains("nobody can be named"), "{untold}");
    let read = reading(&machine.ctx, Some(&both()));
    assert_eq!(read.and_then(|one| one.older_password_untold), Some(untold));
    assert_eq!(asked_again(&machine).await, Some(Vec::new()));

    let (done, machine, _) = restored("restored-older-nobody", unchanged()).await;
    assert_eq!(
        (done.older_password.len(), done.older_password_untold),
        (0, None)
    );
    assert_eq!(reading(&machine.ctx, Some(&both())), None);
}
