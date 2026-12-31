//! A data drive that goes while a plugin's service starts.

use super::*;
use crate::error::codes::life::NO_DATA_LOCATION;
use crate::test_support::{a_placed, an_installed, drive_going};

const WENT: &str = "went away while services were starting";

/// The plugin of one service that takes the library.
fn over_the_library() -> crate::plugin::Installed {
    let mut placed = a_placed("komga", &[], Some(25600));
    placed.takes_data = true;
    an_installed("comics", vec![placed])
}

/// An install whose drive goes as its service starts is put back, and says that beneath.
#[tokio::test(start_paused = true)]
async fn an_install_whose_drive_goes_as_it_starts_is_put_back_and_says_so() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("drive-going", runner, answering(200));
    let runner = drive_going(&mut ctx, "up");

    let refused = installing(&ctx, &source("drive-going", PROVING)).await;

    assert!(runner.ran("up"));
    let cause = refused.err().and_then(|problem| problem.cause);
    assert!(
        cause
            .as_ref()
            .is_some_and(|one| one.code == NO_DATA_LOCATION && one.summary.contains(WENT)),
        "{cause:?}"
    );
    assert!(on(&ctx).await.is_none(), "nothing is installed");
}

/// A version put on over a drive that goes meanwhile is said not to have come up, with why.
#[tokio::test(start_paused = true)]
async fn a_version_whose_drive_goes_as_it_starts_did_not_come_up() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("drive-going-up", runner, answering(200));
    let _runner = drive_going(&mut ctx, "up");
    let stack = stack_of(&ctx);

    let why = super::super::proving::up(&ctx, &over_the_library(), &stack, &[]).await;

    assert!(
        why.as_ref().is_some_and(|why| why.contains(WENT)),
        "{why:?}"
    );
}

/// An upstream started again over a drive that goes meanwhile was not started again.
#[tokio::test(start_paused = true)]
async fn an_upstream_whose_drive_goes_as_it_restarts_was_not_started_again() {
    use crate::seed::run::owning::Restarts as _;
    let installed = over_the_library();
    let Some(placed) = installed.services.first() else {
        unreachable!("the plugin places one service");
    };
    let adapter = lemonfiber_contract::Contracted::new(
        Fake::silent(),
        "http://127.0.0.1:8080".to_owned(),
        "komga".to_owned(),
        "the-key".to_owned(),
    );
    let mut ctx = a_context().build();
    let runner = drive_going(&mut ctx, "restart");
    let restarted = super::super::proving::Restarted {
        ctx: &ctx,
        stack: Path::new("/srv/stack"),
        installed: &installed,
        placed,
        adapter: &adapter,
    };

    let failed = restarted.restarted().await;

    assert!(runner.ran("restart"));
    assert!(
        matches!(&failed, Err(crate::ports::service::Failure::Refused { detail, .. })
            if detail.contains(WENT)),
        "{failed:?}"
    );
}
