use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::{claimed, Claim};
use lemonfiber_core::ports::filesystem::FileSystem as _;
use lemonfiber_core::ports::process::{Survivor, Traced};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::machine::{Booted, Living};
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::stopping::Leaving;

use super::{ctx, ctx_asking, lockfile, somebody_else, written};

#[tokio::test]
async fn a_claim_let_go_of_where_nothing_runs_is_given_back_as_the_process_ends() {
    let files = Arc::new(Remembering::default());
    let claim = claimed(&ctx(&files), "up").await;
    let elsewhere = std::thread::spawn(move || drop(claim));
    assert!(elsewhere.join().is_ok());
    assert!(files.at(&lockfile()).is_some());
    Claim::all_given_back().await;
    assert_eq!(files.at(&lockfile()), None);
}

/// What a run that was killed left running is waited for by the next one, which takes the
/// stack by itself once that has ended, and at once where the machine restarted since.
#[tokio::test(start_paused = true)]
async fn what_a_run_that_has_gone_left_is_waited_for_until_it_has_ended() {
    for (at, waits) in [(None, true), (Some(1_001), false)] {
        let files = Arc::new(Remembering::default());
        let theirs = written(somebody_else(), 1_000, "up");
        files.write(&lockfile(), &theirs).await;
        let left = Survivor {
            pid: 41,
            started: 1_005,
            name: "docker".to_owned(),
            booted: 0,
        };
        let runner = Arc::new(Leaving::tracing(Traced {
            running: vec![left],
            every: true,
        }));
        let heard = Arc::new(Heard::default());
        let mut ctx = ctx_asking(&files, &heard, &Living::saying(&[Some(false)]))
            .with_started(Arc::new(Booted { at, power: None }));
        ctx.seams.runner = Arc::clone(&runner) as Arc<_>;

        let began = tokio::time::Instant::now();
        let (taken, ()) = tokio::join!(claimed(&ctx, "down"), async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            runner.all_ended();
        });

        assert!(taken.is_ok());
        let said = heard.said().join(" / ");
        assert_eq!(said.contains("docker (process 41)"), waits, "{said}");
        assert_eq!(began.elapsed() > Duration::from_secs(1), waits);
    }
}
