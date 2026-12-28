//! A seed holding the stack while it wires it, and nobody else's work beside it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_fixtures::remembering::Remembering;

use super::*;
use crate::app::engine::{claimed, released, LOCKFILE};
use crate::ports::http::{Http, Request, Response, Unreachable};
use crate::ports::FileSystem;
use crate::test_support::media::{answered, identity, taken};

/// How long the media server takes to answer.
const ANSWERS_IN: Duration = Duration::from_secs(1);

/// A media server whose first setup is open until an administrator is made on it, and which
/// takes no second one.
struct FirstSetup {
    before: Arc<Fake>,
    after: Arc<Fake>,
    made: AtomicBool,
}

impl FirstSetup {
    fn open() -> Arc<Self> {
        let made = (identity("create_admin"), taken());
        Arc::new(Self {
            before: Fake::by_path(vec![
                (identity("startup_completed"), answered(&false)),
                made,
            ]),
            after: Fake::by_path(vec![(identity("startup_completed"), answered(&true))]),
            made: AtomicBool::new(false),
        })
    }

    /// Each administrator asked for while the setup was open, as it was asked for.
    fn made(&self) -> Vec<String> {
        self.before
            .requests()
            .into_iter()
            .filter(|asked| asked.url.ends_with(identity("create_admin")))
            .filter_map(|asked| asked.body)
            .collect()
    }
}

#[async_trait]
impl Http for FirstSetup {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        let answering = if self.made.load(Ordering::SeqCst) {
            &self.after
        } else {
            &self.before
        };
        if request.url.ends_with(identity("create_admin")) {
            self.made.store(true, Ordering::SeqCst);
        }
        let answer = answering.send(request).await;
        tokio::time::sleep(ANSWERS_IN).await;
        answer
    }
}

/// `ctx` keeping its claim in `files`.
fn claiming(mut ctx: Ctx, files: &Arc<Remembering>) -> Ctx {
    ctx.seams.filesystem = Arc::clone(files) as Arc<dyn FileSystem>;
    ctx
}

/// Two seeds in a media server's first setup make one administrator, with the password that
/// is recorded.
#[tokio::test(start_paused = true)]
async fn two_seeds_in_a_first_setup_leave_one_password_and_it_is_the_one_in_force() {
    let server = FirstSetup::open();
    let env = config_scratch("two-seeds");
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
    let made = server.made();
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
            assert!(ran.asked().is_empty(), "{holder}: {:?}", ran.asked());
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
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert_eq!(files.at(&env.with_file_name(LOCKFILE)), None);
}
