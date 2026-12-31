use super::{asked_for, finishing, told, unfinished};
use crate::accesses::Accesses;
use crate::app::Ctx;
use crate::config::paths::ACCESSES;
use crate::doctor::open_accounts::tests::machine;
use crate::instant::Instant;
use crate::ports::service::Member;
use crate::test_support::media;

/// A removal of ana's begun on account 9 and one of bo's on account 7, which is still held.
fn begun(ctx: &Ctx) {
    let mut held = Accesses::default();
    for (id, name) in [("9", "ana"), ("7", "bo")] {
        let access = held.accounts.entry(id.to_owned()).or_default();
        access.name = name.to_owned();
        access.removing = Some(Instant::EPOCH);
    }
    held.accounts.entry("5".to_owned()).or_default().name = "cy".to_owned();
    crate::app::record::keep_beside(ctx, ACCESSES, &held);
}

fn ids(members: &[Member]) -> Vec<&str> {
    members.iter().map(|one| one.id.as_str()).collect()
}

/// Only an account whose removal was begun and that the media server holds no more is one, and
/// somebody new under the same name is not taken for them.
#[test]
fn a_leftover_note_never_names_somebody_new_under_the_same_name() {
    let ctx = machine("half-gone", None);
    begun(&ctx);
    let household = [
        media::member("7", "bo", true),
        media::member("12", "Ana", true),
    ];

    let gone = unfinished(&ctx, &household).unwrap_or_default();

    assert_eq!(ids(&gone), ["9"]);
    let by_id = asked_for(&ctx, &household, "9");
    let by_name = asked_for(&ctx, &household, "ANA");
    assert!([by_id, by_name]
        .iter()
        .all(|one| one.as_ref().is_some_and(|one| one.id == "9")));
    assert_eq!(asked_for(&ctx, &household, "cy"), None);
}

/// The command that finishes it names the account they had where the name is somebody's again.
#[test]
fn what_finishes_it_names_the_account_where_the_name_is_taken() {
    let gone = media::member("9", "ana", false);

    assert_eq!(finishing(&gone, &[]), "lemonfiber remove ana");
    let household = [media::member("12", "Ana", true)];
    assert_eq!(finishing(&gone, &household), "lemonfiber remove 9");
    let said = told(&gone, &household);
    assert!(said.summary.contains("ana") && said.code.as_str() == "REMOVE-8");
}
