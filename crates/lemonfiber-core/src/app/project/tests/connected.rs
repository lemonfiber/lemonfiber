//! A record of a connected media server that cannot be read: nothing is started over it and
//! no project is written, since that project would run lemonfiber's own server in its place.

use super::{machine, manifest, plan};
use crate::app::Ctx;
use crate::config::paths::CONNECTED;
use crate::error::codes::config::CONFIG_UNREADABLE;

/// What preparing the project for a run, starting where `starting`, came to: the code and
/// the words it was refused with, where it was.
async fn preparing(ctx: &Ctx, starting: bool) -> Result<(), (String, String)> {
    let manifest = manifest().ok_or_else(|| (String::new(), String::new()))?;
    super::super::prepared(ctx, &manifest, &plan(), starting)
        .await
        .map(|_| ())
        .map_err(|problem| (problem.code.to_string(), problem.summary.clone()))
}

/// Write `value` as the machine's record of the connection, by hand.
fn recorded_as(ctx: &Ctx, value: &str) {
    let at = crate::app::targets::beside_env(ctx, CONNECTED).unwrap_or_default();
    assert!(std::fs::write(at, value).is_ok());
}

#[tokio::test]
async fn a_start_over_an_unreadable_record_is_refused_naming_it_and_writes_nothing() {
    let (ctx, project) = machine("connected-start");
    recorded_as(&ctx, "not a record");

    let refused = preparing(&ctx, true).await;

    assert!(
        matches!(&refused, Err((code, summary))
            if *code == CONFIG_UNREADABLE.to_string() && summary.contains(CONNECTED)),
        "{refused:?}"
    );
    assert!(!project.join(crate::project::FILE).exists());
}

#[tokio::test]
async fn a_run_starting_nothing_over_an_unreadable_record_leaves_the_project_as_it_stands() {
    let (ctx, project) = machine("connected-stop");
    assert_eq!(preparing(&ctx, false).await, Ok(()));
    let written = std::fs::read_to_string(project.join(crate::project::FILE)).ok();
    assert!(written.is_some());
    recorded_as(&ctx, "not a record");

    assert_eq!(preparing(&ctx, false).await, Ok(()));
    assert_eq!(
        std::fs::read_to_string(project.join(crate::project::FILE)).ok(),
        written
    );
}
