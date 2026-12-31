use std::sync::Arc;

use super::{begun, leaving, noted, stays};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::invite::standing::{held, take_back};
use crate::app::targets::identity;
use crate::app::Ctx;
use crate::instant::Instant;
use crate::ports::service::Invited;
use crate::test_support::media::{self, member};

/// A run that keeps its archives in a layout of its own.
fn machine() -> Ctx {
    let ctx = crate::test_support::a_context().build();
    keeping_apart(ctx, &Arc::new(FakeArchive::roomy()))
}

/// Whom `ctx` notes as taken out since `copied`.
fn since(ctx: &Ctx, copied: Instant) -> Vec<String> {
    let noted = noted(ctx).unwrap_or_default();
    noted.since(copied).map(|one| one.name.clone()).collect()
}

#[test]
fn whoever_is_taken_out_is_noted_until_they_stay_after_all() {
    let ctx = machine();
    let now = ctx.stamp();
    let later = Instant::from_seconds(now.seconds() + 1);

    begun(&ctx);
    assert!(noted(&ctx).is_ok_and(|one| one.reaches(now)));
    assert!(noted(&ctx).is_ok_and(|one| !one.reaches(Instant::from_seconds(1))));
    for _ in 0..2 {
        assert_eq!(leaving(&ctx, &member("b", "Bea", true)), None);
    }

    assert_eq!(since(&ctx, now), ["Bea"], "that very moment counts");
    assert!(since(&ctx, later).is_empty());
    stays(&ctx, "b");
    assert!(since(&ctx, now).is_empty());
}

#[test]
fn a_rehearsal_and_a_run_that_keeps_nothing_note_nobody() {
    let ctx = machine().rehearsing();
    assert_eq!(leaving(&ctx, &member("b", "Bea", true)), None);
    assert!(since(&ctx, Instant::from_seconds(1)).is_empty());
    let nowhere = crate::test_support::a_context().build();
    assert_eq!(leaving(&nowhere, &member("b", "Bea", true)), None);
}

#[test]
fn somebody_who_cannot_be_noted_is_said_and_never_taken_for_nobody() {
    let ctx = machine();
    let at = ctx.archives.as_ref().map(|kept| kept.paths.removed());
    let at = at.unwrap_or_default();
    let _ = at.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(&at, "{").is_ok());

    assert!(noted(&ctx).is_err());
    let said = leaving(&ctx, &member("b", "Bea", true)).unwrap_or_default();
    assert!(said.contains("could not be noted"), "{said}");
}

/// An invitation nobody took up is a removal once it is taken back, so a restore does not bring its
/// account back, and none where the media server keeps it.
#[tokio::test]
async fn an_invitation_taken_back_is_noted_unless_its_account_stays() {
    for (name, answer, gone) in [
        ("removals-swept", media::taken(), &["Bo"][..]),
        ("removals-stays", media::refusing(), &[]),
    ] {
        let env_file = crate::test_support::env_at(name, "a-password");
        let long_ago = Instant::from_seconds(1_767_517_200);
        let record = serde_json::json!({
            "7": { "offered": long_ago, "lapses": long_ago.later(2 * 86_400), "made": true }
        });
        let at = env_file.with_file_name("invitations.json");
        assert!(std::fs::write(at, media::on_offer(&record)).is_ok());
        let mut owner = member("1", "admin", true);
        owner.access.administrator = true;
        let offered = [Invited {
            member: "7".to_owned(),
            at: Some(long_ago),
        }];
        let all = [owner.clone(), member("7", "Bo", false)];
        let mut routes = media::household(&all, &owner, &offered);
        routes.insert(0, (media::identity("withdraw"), vec![answer]));
        let http = lemonfiber_fixtures::http::Fake::by_path_in_turn(routes);
        let ctx = crate::test_support::a_context()
            .engine(Arc::new(media::running_to_invite()))
            .settings(crate::config::Settings {
                stack_dir: Some(env_file.with_file_name("data").join("stack")),
                env_file: Some(env_file.to_path_buf()),
                ..crate::config::Settings::default()
            })
            .holding(env_file)
            .build()
            .with_http(http.clone());
        let ctx = keeping_apart(ctx, &Arc::new(FakeArchive::roomy()));
        let ctx = media::inviting_in(ctx);
        let manifest = ctx.stack.manifest();
        let manifest = manifest.unwrap_or_else(|why| unreachable!("{why}"));
        let server = identity(&ctx, &manifest).await;
        let server = server.unwrap_or_else(|| unreachable!("the media server is installed"));

        let now = held(&ctx, server.as_ref()).await;
        let now = now.unwrap_or_else(|why| unreachable!("the record reads: {why:?}"));
        take_back(&ctx, server.as_ref(), &now.spent).await;

        assert_eq!(media::asked_about(&http.requests(), "withdraw"), ["7"]);
        assert_eq!(since(&ctx, Instant::from_seconds(1)), gone, "{name}");
    }
}
