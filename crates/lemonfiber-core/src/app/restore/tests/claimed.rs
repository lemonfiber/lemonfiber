//! What a restore does to lemonfiber's record that it claimed the services it puts back.

use std::sync::Arc;

use super::super::{run, Consent, Kept};
use crate::app::fixtures::{ctx_at, keeping, FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::SCHEMA;
use crate::baseline::Baseline;
use crate::error::codes::restore::{CLAIM_UNFORGOTTEN, NEEDS_REPOINT, UNSAFE};
use crate::seed::run::owning::{FIELD, UNDER};
use lemonfiber_fixtures::support::Reporting;

/// The service a restore puts back.
const SERVICE: &str = "sonarr";

/// A stopped run at the archives' data root keeping them through `vault`, whose baseline
/// records lemonfiber holding the service and another.
fn recorded(name: &str, vault: &Arc<FakeArchive>) -> Ctx {
    let mut ctx = ctx_at(name);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &[SERVICE],
        crate::ports::docker::Lifecycle::Exited,
        crate::ports::docker::Health::None,
    ));
    ctx.settings.data_root = Some(std::path::PathBuf::from("/srv/media"));
    let mut baseline = Baseline::new();
    for service in [SERVICE, "radarr"] {
        baseline.record(service, FIELD, "ours", ctx.stamp());
        baseline.record(service, UNDER, "100", ctx.stamp());
    }
    crate::seed::run::save_baseline(&ctx, &baseline);
    keeping(ctx, vault)
}

/// What the baseline at `ctx` records of who holds each of the two services.
fn held(ctx: &Ctx) -> [Option<String>; 2] {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    [SERVICE, "radarr"].map(|one| baseline.expected(one, FIELD).map(str::to_owned))
}

/// A restore of what `vault` holds, agreed to.
async fn restored(ctx: &Ctx) -> Result<bool, crate::error::Code> {
    run(
        ctx,
        &Kept::Named("lemonfiber-one.tar.gz".to_owned()),
        false,
        &Consent::Standing,
    )
    .await
    .map(|said| said.done.is_some())
    .map_err(|problem| problem.code)
}

#[tokio::test]
async fn a_restore_of_one_service_forgets_that_lemonfiber_holds_it_before_unpacking() {
    let vault = Arc::new(FakeArchive::of_service(SERVICE));
    let ctx = recorded("restore-claimed-one", &vault);

    let restoration = restored(&ctx).await;

    assert_eq!(restoration, Ok(true));
    assert_eq!(held(&ctx), [None, Some("ours".to_owned())]);
    let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    assert_eq!(baseline.expected(SERVICE, UNDER), None);
    assert_eq!(vault.aims(), [[format!("services/{SERVICE}")]]);
}

#[tokio::test]
async fn a_restore_of_the_whole_stack_forgets_who_holds_every_part_before_unpacking() {
    let whole = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let ctx = recorded("restore-claimed-whole", &whole);

    let restoration = restored(&ctx).await;

    assert_eq!(restoration, Ok(true));
    assert_eq!(held(&ctx), [None, None]);
    assert_eq!(whole.aims(), [["services", "stack", "config"]]);
}

#[tokio::test]
async fn a_restore_only_listed_leaves_who_holds_each_part_and_unpacks_nothing() {
    let one = Arc::new(FakeArchive::of_service(SERVICE));
    let unagreed = recorded("restore-claimed-unagreed", &one);

    let listed = run(
        &unagreed,
        &Kept::Named("lemonfiber-one.tar.gz".to_owned()),
        false,
        &Consent::List,
    )
    .await;

    assert!(listed.is_ok_and(|said| said.done.is_none()));
    let both = [Some("ours".to_owned()), Some("ours".to_owned())];
    assert_eq!(held(&unagreed), both);
    assert!(one.extractions().is_empty());
}

#[tokio::test]
async fn a_restore_naming_no_service_this_machine_runs_is_refused_and_keeps_every_record() {
    for named in ["Sonarr", "sonarr-elsewhere"] {
        let one = Arc::new(FakeArchive::of_service(named));
        let ctx = recorded(&format!("restore-claimed-named-{named}"), &one);

        let restoration = restored(&ctx).await;

        assert_eq!(restoration, Err(UNSAFE), "{named}");
        let both = [Some("ours".to_owned()), Some("ours".to_owned())];
        assert_eq!(held(&ctx), both, "{named}");
        assert!(one.extractions().is_empty(), "{named}");
    }
}

#[tokio::test]
async fn a_restore_of_one_service_where_what_runs_cannot_be_read_goes_by_the_name_alone() {
    let one = Arc::new(FakeArchive::of_service("sonarr-elsewhere"));
    let mut unread = recorded("restore-claimed-named-unread", &one);
    unread.stack = crate::test_support::nowhere();

    let restoration = restored(&unread).await;

    assert_eq!(restoration, Ok(true));
    assert_eq!(one.aims(), [["services/sonarr-elsewhere"]]);
}

#[tokio::test]
async fn a_restore_held_for_a_re_point_keeps_who_holds_each_part() {
    let one = Arc::new(FakeArchive::of_service(SERVICE));
    let mut elsewhere = recorded("restore-claimed-repoint", &one);
    elsewhere.settings.data_root = Some(std::path::PathBuf::from("/mnt/library"));

    let restoration = restored(&elsewhere).await;

    assert_eq!(restoration, Err(NEEDS_REPOINT));
    let both = [Some("ours".to_owned()), Some("ours".to_owned())];
    assert_eq!(held(&elsewhere), both);
    assert!(one.extractions().is_empty());
}

#[tokio::test]
async fn a_restore_over_a_record_that_cannot_be_read_is_refused_and_unpacks_nothing() {
    let one = Arc::new(FakeArchive::of_service(SERVICE));
    let ctx = recorded("restore-claimed-unread", &one);
    let Some(path) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE) else {
        unreachable!("the context keeps its environment file somewhere")
    };
    assert!(std::fs::write(&path, "not a baseline").is_ok());

    let restoration = restored(&ctx).await;

    assert_eq!(restoration, Err(CLAIM_UNFORGOTTEN));
    assert!(one.extractions().is_empty(), "nothing was unpacked");
    let kept = std::fs::read_to_string(&path);
    assert_eq!(kept.ok().as_deref(), Some("not a baseline"));
}

#[tokio::test]
async fn a_restore_refused_before_it_overwrote_anything_revokes_no_device_key() {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let (ctx, device_keys) =
        super::holding_a_device_key("restore-claimed-keys-kept", "/srv/media", &vault);
    let Some(path) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE) else {
        unreachable!("the context keeps its environment file somewhere")
    };
    assert!(std::fs::write(&path, "not a baseline").is_ok());

    let restoration = run(&ctx, &super::kept(), false, &Consent::Standing).await;

    let refusal = restoration.err().map(|problem| problem.code);
    assert_eq!(refusal, Some(CLAIM_UNFORGOTTEN));
    assert!(super::pixel_stands(&device_keys));
    assert!(vault.extractions().is_empty());
}

#[cfg(unix)]
mod unwritable {
    use std::sync::Arc;

    use super::{recorded, restored, SERVICE};
    use crate::app::fixtures::FakeArchive;
    use crate::error::codes::restore::CLAIM_UNFORGOTTEN;
    use crate::test_support::Unwritable;

    #[tokio::test]
    async fn a_restore_that_cannot_forget_who_holds_the_service_is_refused_and_unpacks_nothing() {
        let vault = Arc::new(FakeArchive::of_service(SERVICE));
        let ctx = recorded("restore-claimed-unwritable", &vault);
        let unwritable = Unwritable::beside(&ctx);

        let restoration = restored(&ctx).await;

        drop(unwritable);
        assert_eq!(restoration, Err(CLAIM_UNFORGOTTEN));
        assert!(vault.extractions().is_empty(), "nothing was unpacked");
    }
}
