//! A data root the setting names that is refused: no project is written from it, a start
//! over it is refused naming it, and a run that starts nothing still goes ahead.

use super::{machine, manifest, plan};
use crate::app::Ctx;
use crate::error::codes::storage::ROOT_REFUSED;
use lemonfiber_fixtures::ports::STAMPED;

/// An NFS export whose server is no host name.
const REFUSED: &str = "nfs://nas local/volume1";

/// What preparing the project for a run, starting where `starting`, came to.
async fn preparing(ctx: &Ctx, starting: bool) -> Result<(), String> {
    let manifest = manifest().ok_or_else(String::new)?;
    super::super::prepared(ctx, &manifest, &plan(), starting)
        .await
        .map(|_| ())
        .map_err(|problem| problem.code.to_string())
}

/// Write `value` as the machine's data root, by hand.
fn rooted_at(ctx: &Ctx, value: &str) {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(crate::config::store::set(&env, crate::config::DATA_ROOT_KEY, value).is_ok());
}

#[tokio::test]
async fn a_start_over_a_refused_data_root_is_refused_naming_it_and_writes_nothing() {
    let (ctx, project) = machine("rooted-start");
    rooted_at(&ctx, REFUSED);

    assert_eq!(preparing(&ctx, true).await, Err(ROOT_REFUSED.to_string()));
    assert!(!project.join(crate::project::FILE).exists());
}

#[tokio::test]
async fn a_run_starting_nothing_over_a_refused_data_root_leaves_the_project_as_it_stands() {
    let (ctx, project) = machine("rooted-stop");
    rooted_at(&ctx, "/srv/media");
    assert_eq!(preparing(&ctx, false).await, Ok(()));
    let written = std::fs::read_to_string(project.join(crate::project::FILE)).ok();
    assert!(
        written
            .as_deref()
            .is_some_and(|text| text.contains("/srv/media"))
    );
    rooted_at(&ctx, REFUSED);

    assert_eq!(preparing(&ctx, false).await, Ok(()));
    assert_eq!(
        std::fs::read_to_string(project.join(crate::project::FILE)).ok(),
        written
    );
}

#[test]
fn a_rewrite_over_a_refused_data_root_is_refused_naming_it() {
    let (ctx, project) = machine("rooted-rewrite");
    rooted_at(&ctx, REFUSED);

    let rewritten = manifest().map(|manifest| {
        super::super::rewritten(&ctx, &manifest, &[], "plugin tools", STAMPED)
            .map_err(|problem| (problem.code.to_string(), problem.summary.clone()))
    });

    assert!(
        matches!(&rewritten, Some(Err((code, summary))) if *code == ROOT_REFUSED.to_string() && summary.contains(REFUSED)),
        "{rewritten:?}"
    );
    assert!(!project.join(crate::project::FILE).exists());
}
