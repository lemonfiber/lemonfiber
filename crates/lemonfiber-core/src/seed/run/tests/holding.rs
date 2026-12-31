//! A seed holding the stack while it wires it, and nobody else's work beside it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lemonfiber_fixtures::remembering::Remembering;

use super::*;
use crate::app::engine::{claimed, released, LOCKFILE};
use crate::ports::http::Http;
use crate::ports::FileSystem;
use crate::test_support::media::{answered, identity, moved_in, taken};

/// How long the media server takes to answer.
const ANSWERS_IN: Duration = Duration::from_secs(1);

/// A media server whose first setup is open until an administrator is made on it, and which
/// takes no second one.
fn first_setup() -> Arc<Fake> {
    let before = Fake::by_path(vec![
        (identity("startup_completed"), answered(&false)),
        (identity("create_admin"), taken()),
    ]);
    let after = Fake::by_path(vec![(identity("startup_completed"), answered(&true))]);
    let made = AtomicBool::new(false);
    Fake::handing(move |request| {
        let makes = request.url.ends_with(identity("create_admin"));
        let answering = if made.fetch_or(makes, Ordering::SeqCst) {
            Arc::clone(&after)
        } else {
            Arc::clone(&before)
        };
        Box::pin(async move {
            let answer = answering.send(&request).await;
            tokio::time::sleep(ANSWERS_IN).await;
            answer
        })
    })
}

/// Each administrator `server` was asked to make, as it was asked for.
fn made(server: &Fake) -> Vec<String> {
    server
        .requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with(identity("create_admin")))
        .filter_map(|asked| asked.body)
        .collect()
}

/// `ctx` with the media server's plugin installed, keeping its claim in `files`.
fn claiming(mut ctx: Ctx, files: &Arc<Remembering>) -> Ctx {
    moved_in(&ctx);
    ctx.seams.filesystem = Arc::clone(files) as Arc<dyn FileSystem>;
    ctx
}

/// Two seeds in a media server's first setup make one administrator, with the password that
/// is recorded.
#[tokio::test(start_paused = true)]
async fn two_seeds_in_a_first_setup_leave_one_password_and_it_is_the_one_in_force() {
    let server = first_setup();
    let env = config_scratch("two-seeds");
    let _ = std::fs::create_dir_all(env.parent().unwrap_or(&env));
    let files = Arc::new(Remembering::default());
    let ctx = claiming(
        seed_ctx(true, Some(vec![7; 64]), Some(env.to_path_buf()))
            .with_http(Arc::clone(&server) as Arc<dyn Http>),
        &files,
    );

    let (one, other) = tokio::join!(
        crate::seed::run::seed(&ctx, false),
        crate::seed::run::seed(&ctx, false)
    );

    assert!(one.is_ok() && other.is_ok(), "{one:?} {other:?}");
    let made = made(&server);
    let recorded = recorded_secret(&ctx, crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY);
    assert_eq!(made.len(), 1, "{made:?}");
    assert!(
        recorded
            .as_ref()
            .is_some_and(|password| made.iter().all(|one| one.contains(password))),
        "{recorded:?}"
    );
}

/// While a backup or a restore holds the stack a seed asks no service anything and starts
/// nothing, and does its work once that is done.
#[tokio::test(start_paused = true)]
async fn a_seed_beside_a_backup_or_a_restore_touches_nothing_until_it_is_done() {
    for holder in ["backup", "restore"] {
        let http = household(true, true);
        let files = Arc::new(Remembering::default());
        let ran = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
            lemonfiber_fixtures::support::spoke(""),
        )));
        let mut ctx = claiming(
            recorded_ctx(true, Some(vec![7; 64]), "seed-beside").with_http(http.clone()),
            &files,
        );
        ctx.seams.runner = ran.clone();
        let held = claimed(&ctx, holder).await;
        let held = held.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));

        let (seeded, ()) = tokio::join!(crate::seed::run::seed(&ctx, false), async {
            tokio::time::sleep(Duration::from_secs(120)).await;
            assert!(
                http.requests().is_empty(),
                "{holder}: {:?}",
                http.requests()
            );
            assert!(ran.seen().is_empty(), "{holder}: {:?}", ran.seen());
            released(held).await;
        });

        assert!(seeded.is_ok(), "{seeded:?}");
        assert!(!http.requests().is_empty(), "{holder}");
    }
}

/// A seed lets go of the stack between its passes, where it only waits for a service to
/// answer, so what waits for it goes ahead.
#[tokio::test(start_paused = true)]
async fn a_seed_waiting_for_a_service_lets_others_work_on_the_stack() {
    let files = Arc::new(Remembering::default());
    let ctx = claiming(
        recorded_ctx(true, Some(vec![7; 64]), "seed-lets-go"),
        &files,
    );
    let began = tokio::time::Instant::now();

    let (seeded, stopped) = tokio::join!(crate::seed::run::seed(&ctx, false), async {
        tokio::time::sleep(Duration::from_millis(1)).await;
        let stopping = claimed(&ctx, "down").await;
        let waited = began.elapsed();
        if let Ok(stopping) = stopping {
            released(stopping).await;
        }
        waited
    });

    let seeded = seeded.unwrap_or_else(|why| unreachable!("the stack reads: {why:?}"));
    assert!(began.elapsed() >= Duration::from_secs(60), "{seeded:?}");
    assert!(stopped < Duration::from_secs(15), "{stopped:?}");
    assert_eq!(standing(&ctx, &files), None);
}

/// `ctx`'s seed, on its way on a task of its own.
fn on_its_way(
    ctx: &Ctx,
) -> tokio::task::JoinHandle<Result<crate::seed::Report, Box<crate::error::Problem>>> {
    let ctx = ctx.clone();
    tokio::spawn(async move { crate::seed::run::seed(&ctx, false).await })
}

/// The claim on the stack `ctx` works on, as `files` holds it.
fn standing(ctx: &Ctx, files: &Remembering) -> Option<String> {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    files.at(&env.with_file_name(LOCKFILE))
}

/// A seed ended while it waits for a service's answer, as a signal or a browser ends it, gives
/// the stack back.
#[tokio::test(start_paused = true)]
async fn a_seed_ended_part_way_gives_the_stack_back() {
    let files = Arc::new(Remembering::default());
    let ctx = claiming(
        recorded_ctx(true, Some(vec![7; 64]), "seed-ended")
            .with_http(first_setup() as Arc<dyn Http>),
        &files,
    );
    let seeding = on_its_way(&ctx);
    tokio::time::sleep(ANSWERS_IN / 2).await;
    let held = standing(&ctx, &files);
    assert!(held.is_some_and(|claim| claim.contains("seed")));

    seeding.abort();
    assert!(seeding.await.is_err());
    tokio::time::sleep(Duration::from_millis(1)).await;

    assert_eq!(standing(&ctx, &files), None);
}

/// Where every service takes the whole of its time and answers nothing, whoever waits for the
/// stack has it once the pass is done, and is not turned away.
#[tokio::test(start_paused = true)]
async fn services_that_never_answer_keep_nobody_out() {
    let files = Arc::new(Remembering::default());
    let ctx = claiming(
        recorded_ctx(true, Some(vec![7; 64]), "seed-slow").with_http(Fake::handing(|_| {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(30)).await;
                Err(crate::ports::http::Unreachable::once("late", "timed out"))
            })
        })),
        &files,
    );
    let began = tokio::time::Instant::now();
    let seeding = on_its_way(&ctx);
    tokio::time::sleep(Duration::from_secs(1)).await;

    let stopping = claimed(&ctx, "down").await;

    let waited = began.elapsed();
    assert!(stopping.is_ok(), "after {waited:?}: {:?}", stopping.err());
    assert!(waited < Duration::from_secs(600), "{waited:?}");
    if let Ok(stopping) = stopping {
        released(stopping).await;
    }
    assert!(seeding.await.is_ok_and(|seeded| seeded.is_ok()));
}

/// A seed told to take the stack by force takes it from whoever holds it as the seed begins,
/// and not from one that took its turn between two passes.
#[tokio::test(start_paused = true)]
async fn a_seed_by_force_takes_the_stack_once() {
    let files = Arc::new(Remembering::default());
    let ctx = claiming(recorded_ctx(true, Some(vec![7; 64]), "seed-forced"), &files);
    let before = claimed(&ctx, "up").await;
    assert!(before.is_ok());
    let seeding = on_its_way(&ctx.clone().forcing());
    tokio::time::sleep(Duration::from_secs(1)).await;

    let between = claimed(&ctx, "backup").await;
    assert!(between.is_ok(), "{:?}", between.err());
    tokio::time::sleep(Duration::from_secs(120)).await;

    let held = standing(&ctx, &files);
    assert!(held.is_some_and(|claim| claim.contains("backup")));
    if let Ok(between) = between {
        released(between).await;
    }
    assert!(seeding.await.is_ok_and(|seeded| seeded.is_ok()));
    drop(before);
}

/// A rehearsed seed says once what holds the stack, however many passes it takes.
#[tokio::test(start_paused = true)]
async fn a_rehearsed_seed_says_once_that_the_stack_is_held() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = claiming(
        recorded_ctx(true, Some(vec![7; 64]), "seed-rehearsed"),
        &files,
    );
    let held = claimed(&ctx, "backup").await;
    let rehearsing = ctx
        .clone()
        .rehearsing()
        .with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);

    let seeded = crate::seed::run::seed(&rehearsing, false).await;

    assert!(seeded.is_ok(), "{seeded:?}");
    let said = heard.said();
    let of_it = said.iter().filter(|line| line.contains("(backup)")).count();
    assert_eq!(of_it, 1, "{said:?}");
    assert!(heard.waited().is_empty());
    if let Ok(held) = held {
        released(held).await;
    }
}

/// A seed that is part of an operation holding the stack never waits for that operation.
#[tokio::test(start_paused = true)]
async fn a_seed_within_an_operation_does_not_wait_for_it() {
    let files = Arc::new(Remembering::default());
    let ctx = claiming(
        recorded_ctx(true, Some(vec![7; 64]), "seed-within").with_http(household(true, true)),
        &files,
    );
    let up = claimed(&ctx, "up").await;
    let up = up.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    let began = tokio::time::Instant::now();

    let seeded = crate::seed::run::seed(&up.working(&ctx), false).await;

    assert!(seeded.is_ok(), "{seeded:?}");
    assert!(
        began.elapsed() < Duration::from_secs(120),
        "{:?}",
        began.elapsed()
    );
    assert!(
        standing(&ctx, &files).is_some_and(|claim| claim.contains("up")),
        "the operation holds the stack still"
    );
    released(up).await;
    assert_eq!(standing(&ctx, &files), None);
}

/// A context whose settings are read from `paths` each time it holds the stack, with no
/// service answering.
fn read_from(paths: &crate::config::paths::Paths, files: &Arc<Remembering>) -> (Arc<Fake>, Ctx) {
    let _ = std::fs::create_dir_all(paths.config_dir());
    let http = Fake::silent();
    let ctx = seed_ctx(true, Some(vec![7; 64]), Some(paths.env_file())).with_http(http.clone());
    let ctx = claiming(ctx, files).surrounded_by(crate::config::Surroundings {
        paths: Some(paths.clone()),
        ..crate::config::Surroundings::default()
    });
    (http, ctx)
}

/// Where what `named` keeps is on this machine.
fn kept_in(
    named: &str,
) -> (
    lemonfiber_fixtures::scratch::Scratch,
    crate::config::paths::Paths,
) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::unmade(named);
    let paths = crate::config::paths::Paths::rooted(&scratch.join("config"), &scratch.join("data"));
    (scratch, paths)
}

/// Have the secret store beneath `paths` there and nothing a read of it can answer.
fn unread(paths: &crate::config::paths::Paths) {
    let store = paths
        .env_file()
        .with_file_name(crate::config::paths::SECRETS);
    let _ = std::fs::remove_file(&store);
    assert!(std::fs::create_dir_all(store).is_ok());
}

/// What a seed goes by is read once it holds the stack: what the operation it waited for left
/// behind, and not what stood before.
#[tokio::test(start_paused = true)]
async fn a_seed_reads_the_settings_anew_once_it_holds_the_stack() {
    let (_held, paths) = kept_in("seed-reads-anew");
    let files = Arc::new(Remembering::default());
    let (http, ctx) = read_from(&paths, &files);
    let restore = claimed(&ctx, "restore").await;
    let seeding = on_its_way(&ctx);
    tokio::time::sleep(Duration::from_secs(2)).await;
    unread(&paths);
    if let Ok(restore) = restore {
        released(restore).await;
    }

    let refused = seeding.await.ok().and_then(Result::err);

    assert_eq!(
        refused.map(|why| why.code),
        Some(crate::error::codes::config::CONFIG_UNREADABLE)
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
    assert_eq!(standing(&ctx, &files), None);
}

/// So is what a later pass goes by, which is refused where it cannot be read, and gives the
/// stack back.
#[tokio::test(start_paused = true)]
async fn a_later_pass_reads_the_settings_anew_too() {
    let (_held, paths) = kept_in("seed-passes-anew");
    let files = Arc::new(Remembering::default());
    let (_, ctx) = read_from(&paths, &files);
    let seeding = on_its_way(&ctx);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(standing(&ctx, &files), None, "it waits between two passes");
    unread(&paths);

    let seeded = seeding.await.ok().and_then(Result::ok);

    let failed = seeded.iter().flat_map(|report| &report.wirings).any(|one| {
        matches!(&one.state, State::Failed { detail }
            if detail.contains("could not be tried again"))
    });
    assert!(failed, "{seeded:?}");
    assert_eq!(standing(&ctx, &files), None);
}
