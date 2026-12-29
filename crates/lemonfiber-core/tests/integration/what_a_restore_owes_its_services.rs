//! What a restore leaves to the first start after it: the services connected to each other
//! again, for what runs then, and nobody let back in by it.
//!
//! From here rather than from a `#[cfg(test)]` module because the start and the pass are
//! `async`, and an async path exercised only in-crate has its coverage counted from the copy
//! that never ran.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::archive::Archiving;
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::{Protocols, Settings};
use lemonfiber_core::model::{AfterRestore, OwedAfterRestore, StatusReport};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::service::Member;
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::ports::Following;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{spoke, Keyed, Reporting};
use lemonfiber_testing::media;

use crate::stored::Unasked;

/// What a restore of the services `ids` owes them, written down beneath `scratch`.
fn owing(scratch: &Path, ids: &[&str]) -> Paths {
    let paths = Paths::rooted(&scratch.join("cfg"), &scratch.join("data"));
    let debt = serde_json::json!({ "unwired": ids, "unchecked": ids, "outside": false });
    let at = paths.restored();
    let _ = at.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(&at, debt.to_string()).is_ok());
    paths
}

/// A context over the shipped stack running what `engine` holds, answered by `http`, its
/// records beside `env` and what a restore owes the services `ids` written down.
fn after_a_restore(env: &Path, engine: Reporting, http: Arc<Fake>, ids: &[&str]) -> Ctx {
    let paths = owing(env.parent().unwrap_or(env), ids);
    lemonfiber_testing::a_context()
        .runner(Keyed::answering(vec![("rm", Ok(spoke("")))], Ok(spoke(""))))
        .engine(Arc::new(engine))
        .clock(Following::started())
        .filesystem(Files::empty())
        .images(Pulled::holding(Vec::new()))
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            protocols: Protocols::both(),
            ..Settings::default()
        })
        .build()
        .with_http(http)
        .with_patience(Duration::from_secs(180))
        .with_archives(Archiving {
            paths,
            vault: Arc::new(Unasked),
        })
}

/// Each service of `ids`, running and healthy.
fn running(ids: &[&str]) -> Reporting {
    Reporting::holding(ids, Lifecycle::Running, Health::Healthy)
}

/// The services `owed` names, by id.
fn named(owed: &[OwedAfterRestore]) -> Vec<&str> {
    owed.iter()
        .filter_map(|one| one.service.as_deref())
        .collect()
}

/// What `status` says on `ctx`.
async fn status(ctx: &Ctx) -> StatusReport {
    match dispatch(Command::Status { forms: Vec::new() }, ctx).await {
        Ok(Outcome::Status(report)) => report,
        other => unreachable!("status answers: {other:?}"),
    }
}

/// What a start of `form` on `ctx` says of the last restore.
async fn started(ctx: &Ctx, form: &str) -> Option<AfterRestore> {
    let up = Command::Up {
        forms: vec![form.to_owned()],
        offer: None,
    };
    match dispatch(up, ctx).await {
        Ok(Outcome::Lifecycle(report)) => report.after_restore,
        other => unreachable!("the start answers: {other:?}"),
    }
}

/// Somebody taken away since is switched off in what came back, and wiring the services again
/// neither switches them on nor offers them a way in.
#[tokio::test(start_paused = true)]
async fn nobody_who_was_taken_away_is_let_in_by_wiring_the_services_again() {
    let mut owner = media::member("1", "owner", true);
    owner.access.administrator = true;
    let mut gone: Member = media::member("9", "Ana", true);
    gone.access.disabled = true;
    let http = Fake::by_path_in_turn(media::household(&[owner.clone(), gone], &owner, &[]));
    let env = recorded_admin("restored-nobody-back");
    let engine = media::running().alongside(running(&["jellyfin"]));
    let ctx = media::keyed_in(after_a_restore(
        &env,
        engine,
        http.clone(),
        &["jellyfin", "sonarr"],
    ));

    let seeded = dispatch(Command::Seed, &ctx).await;

    assert!(matches!(seeded, Ok(Outcome::Seed(_))), "{seeded:?}");
    let sent = http.requests();
    assert!(!sent.is_empty(), "the pass reached nothing");
    for operation in ["claimable", "allow", "invite", "unclaim"] {
        assert!(
            media::asked(&sent, operation).is_empty(),
            "{operation} was asked"
        );
    }
    assert!(named(&status(&ctx).await.owed).contains(&"sonarr"));
}

/// A start of the download form wires what runs and leaves what does not owed, and says so
/// itself and through `status`; a rehearsal of it says what is owed and settles nothing.
#[tokio::test(start_paused = true)]
async fn a_start_of_one_form_leaves_what_it_did_not_start_owed_and_names_it() {
    let env = recorded_admin("restored-one-form");
    let ctx = after_a_restore(
        &env,
        running(&["sabnzbd"]),
        Fake::silent(),
        &["jellyfin", "sabnzbd"],
    );

    let would = started(&ctx.clone().rehearsing(), "dl").await;
    assert_eq!(
        would.as_ref().map(|after| named(&after.owed)),
        Some(vec!["jellyfin", "sabnzbd"])
    );

    let after = started(&ctx, "dl").await.unwrap_or_default();

    let jellyfin = after
        .owed
        .iter()
        .find(|one| one.service.as_deref() == Some("jellyfin"));
    assert!(
        jellyfin.is_some_and(|one| one.wiring && one.credentials),
        "{after:?}"
    );
    assert_eq!(status(&ctx).await.owed, after.owed);
}
