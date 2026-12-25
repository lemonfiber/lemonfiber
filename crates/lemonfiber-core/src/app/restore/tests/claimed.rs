//! What a restore does to lemonfiber's record that it claimed the services it puts back.

use std::sync::Arc;

use super::super::{run, Consent, Kept};
use crate::app::fixtures::{ctx_at, keeping, FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::SCHEMA;
use crate::baseline::Baseline;
use crate::error::codes::restore::CLAIM_UNFORGOTTEN;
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
    assert_eq!(vault.extractions().len(), 1);
}

#[tokio::test]
async fn a_restore_of_the_whole_stack_or_one_not_agreed_to_leaves_who_holds_each_part() {
    let whole = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let one = Arc::new(FakeArchive::of_service(SERVICE));
    let of_the_stack = recorded("restore-claimed-whole", &whole);
    let unagreed = recorded("restore-claimed-unagreed", &one);

    let stack = restored(&of_the_stack).await;
    let listed = run(
        &unagreed,
        &Kept::Named("lemonfiber-one.tar.gz".to_owned()),
        false,
        &Consent::List,
    )
    .await;

    assert_eq!(stack, Ok(true));
    assert!(listed.is_ok_and(|said| said.done.is_none()));
    let both = [Some("ours".to_owned()), Some("ours".to_owned())];
    assert_eq!(held(&of_the_stack), both);
    assert_eq!(held(&unagreed), both);
    assert!(one.extractions().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn a_restore_that_cannot_forget_who_holds_the_service_is_refused_and_unpacks_nothing() {
    use std::os::unix::fs::PermissionsExt as _;
    let vault = Arc::new(FakeArchive::of_service(SERVICE));
    let ctx = recorded("restore-claimed-unwritable", &vault);
    let Some(directory) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
    else {
        unreachable!("the context keeps its environment file somewhere")
    };
    let _writable = Writable(directory.clone());
    assert!(std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555)).is_ok());

    let restoration = restored(&ctx).await;

    assert_eq!(restoration, Err(CLAIM_UNFORGOTTEN));
    assert!(vault.extractions().is_empty(), "nothing was unpacked");
}

/// A directory made writable again when this is dropped, whichever way the test ends.
#[cfg(unix)]
struct Writable(std::path::PathBuf);

#[cfg(unix)]
impl Drop for Writable {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}
