//! What a restore does to lemonfiber's record that it claimed the services it puts back.

use std::sync::Arc;

use super::super::{run, Consent, Kept};
use crate::app::fixtures::{ctx_at, keeping, FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::archive::Fault;
use crate::backup::SCHEMA;
use crate::baseline::Baseline;
use crate::error::codes::config::CONFIG_NOT_WRITTEN;
use crate::error::codes::plugin::UNRECORDED;
use crate::error::codes::restore::{CLAIM_UNFORGOTTEN, CORRUPT, NEEDS_REPOINT, UNSAFE};
use crate::error::codes::stack::STACK_UNREADABLE;
use crate::seed::run::owning::{FIELD, UNDER};
use lemonfiber_fixtures::support::Reporting;

/// The service a restore puts back.
const SERVICE: &str = "sonarr";

/// A service only a plugin this build offers brings, which the stack it carries does not.
const PLUGGED: &str = "nzbget";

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
    assert_eq!(
        whole.aims(),
        [[
            "services",
            "stack/compose.generated.yml",
            "stack/.env",
            "stack/mounts",
            "config",
        ]]
    );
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

/// Make the record of what is installed at `ctx` unreadable.
fn unregistered(ctx: &Ctx) {
    let Some(at) = crate::app::plugins::kept_at(ctx) else {
        unreachable!("the context keeps its environment file somewhere")
    };
    assert!(std::fs::write(at, "[[not a register").is_ok());
}

#[tokio::test]
async fn a_restore_of_one_service_is_judged_by_what_runs_and_refused_as_unread_where_it_could_not_look(
) {
    let stacked = Arc::new(FakeArchive::of_service(SERVICE));
    let unregistered_ctx = recorded("restore-claimed-named-unregistered", &stacked);
    unregistered(&unregistered_ctx);
    let kept = crate::app::plugins::kept_at(&unregistered_ctx).unwrap_or_default();
    let beside = kept.parent().unwrap_or(&kept);
    let unregistered_ctx = unregistered_ctx.with_archives(crate::archive::Archiving {
        paths: crate::config::paths::Paths::at(beside, beside),
        vault: Arc::clone(&stacked) as Arc<dyn crate::archive::Vault>,
    });
    let plugged = Arc::new(FakeArchive::of_service(PLUGGED));
    let unplugged_ctx = recorded("restore-claimed-named-unplugged", &plugged);
    unregistered(&unplugged_ctx);
    let carried = unplugged_ctx.stack.manifest();
    assert!(carried.is_ok_and(|stack| {
        !stack.services.is_empty() && stack.services.iter().all(|service| service.id != PLUGGED)
    }));
    let unstacked = Arc::new(FakeArchive::of_service(SERVICE));
    let mut unstacked_ctx = recorded("restore-claimed-named-unstacked", &unstacked);
    unstacked_ctx.stack = crate::test_support::nowhere();
    let neither = Arc::new(FakeArchive::of_service(SERVICE));
    let mut neither_ctx = recorded("restore-claimed-named-neither", &neither);
    neither_ctx.stack = crate::test_support::nowhere();
    unregistered(&neither_ctx);

    let by_the_stack = restored(&unregistered_ctx).await;
    let not_in_the_stack = restored(&unplugged_ctx).await;
    let by_the_register = restored(&unstacked_ctx).await;
    let by_nothing = restored(&neither_ctx).await;

    assert_eq!(by_the_stack, Ok(true));
    assert_eq!(held(&unregistered_ctx), [None, None]);
    let both = [Some("ours".to_owned()), Some("ours".to_owned())];
    for (which, restoration, code, ctx, vault) in [
        (
            "plugins unread",
            not_in_the_stack,
            UNRECORDED,
            &unplugged_ctx,
            &plugged,
        ),
        (
            "stack unread",
            by_the_register,
            STACK_UNREADABLE,
            &unstacked_ctx,
            &unstacked,
        ),
        (
            "neither read",
            by_nothing,
            STACK_UNREADABLE,
            &neither_ctx,
            &neither,
        ),
    ] {
        assert_eq!(restoration, Err(code), "{which}");
        assert_eq!(held(ctx), both, "{which}");
        assert!(vault.extractions().is_empty(), "{which}");
    }
}

/// The bytes of the baseline kept at `ctx`.
fn kept_bytes(ctx: &Ctx) -> Option<Vec<u8>> {
    crate::app::targets::beside_env(ctx, crate::config::paths::BASELINE)
        .and_then(|baseline| std::fs::read(baseline).ok())
}

#[tokio::test]
async fn a_commit_that_fails_before_it_moves_anything_puts_the_record_back_as_it_was() {
    let failing = || Err(Fault::new("data/config: permission denied").while_writing());
    let vault = Arc::new(FakeArchive {
        commit: failing(),
        ..FakeArchive::of_service(SERVICE)
    });
    let ctx = recorded("restore-claimed-uncommitted", &vault);
    let before = kept_bytes(&ctx);
    let keyed = Arc::new(FakeArchive {
        commit: failing(),
        ..FakeArchive::holding(CURRENT, SCHEMA)
    });
    let (keys, device_keys) =
        super::holding_a_device_key("restore-claimed-uncommitted-keys", "/srv/media", &keyed);

    let restoration = restored(&ctx).await;
    let keyed_restoration = run(&keys, &super::kept(), false, &Consent::Standing).await;

    assert_eq!(restoration, Err(CONFIG_NOT_WRITTEN));
    assert!(before.is_some());
    assert_eq!(kept_bytes(&ctx), before);
    let keyed_code = keyed_restoration.err().map(|problem| problem.code);
    assert_eq!(keyed_code, Some(CONFIG_NOT_WRITTEN));
    assert!(super::pixel_stands(&device_keys));
}

#[tokio::test]
async fn a_commit_that_fails_before_it_moves_anything_where_the_record_cannot_be_put_back_says_so()
{
    let unblocked = Arc::new(FakeArchive::of_service(SERVICE));
    let ctx = recorded("restore-claimed-unputback", &unblocked);
    let Some(baseline) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
    else {
        unreachable!("the context keeps its environment file somewhere")
    };
    let vault = Arc::new(FakeArchive {
        commit: Err(Fault::new("data/config: permission denied").while_writing()),
        blocking: Some(baseline),
        ..FakeArchive::of_service(SERVICE)
    });
    let ctx = keeping(ctx, &vault);

    let restoration = restored(&ctx).await;

    assert_eq!(restoration, Err(CLAIM_UNFORGOTTEN));
}

#[tokio::test]
async fn an_archive_refused_before_anything_is_moved_keeps_every_record_and_device_key() {
    for (which, fault, code) in [
        ("truncated", Fault::new("unexpected end of file"), CORRUPT),
        (
            "outside",
            Fault::refused(std::path::Path::new("services/radarr/x"), "outside"),
            UNSAFE,
        ),
    ] {
        let vault = Arc::new(FakeArchive {
            extract: Err(fault),
            ..FakeArchive::of_service(SERVICE)
        });
        let ctx = recorded(&format!("restore-claimed-staged-{which}"), &vault);
        let keyed = Arc::new(FakeArchive {
            extract: vault.extract.clone(),
            ..FakeArchive::holding(CURRENT, SCHEMA)
        });
        let (keys, device_keys) = super::holding_a_device_key(
            &format!("restore-claimed-staged-keys-{which}"),
            "/srv/media",
            &keyed,
        );

        let restoration = restored(&ctx).await;
        let keyed_restoration = run(&keys, &super::kept(), false, &Consent::Standing).await;

        assert_eq!(restoration, Err(code), "{which}");
        let both = [Some("ours".to_owned()), Some("ours".to_owned())];
        assert_eq!(held(&ctx), both, "{which}");
        assert!(vault.extractions().is_empty(), "{which}");
        let keyed_code = keyed_restoration.err().map(|problem| problem.code);
        assert_eq!(keyed_code, Some(code), "{which}");
        assert!(super::pixel_stands(&device_keys), "{which}");
    }
}

#[tokio::test]
async fn a_restore_whose_record_became_unreadable_once_staged_is_refused_and_unpacks_nothing() {
    let unspoiled = Arc::new(FakeArchive::of_service(SERVICE));
    let ctx = recorded("restore-claimed-spoiled", &unspoiled);
    let Some(baseline) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
    else {
        unreachable!("the context keeps its environment file somewhere")
    };
    let vault = Arc::new(FakeArchive {
        spoiling: Some(baseline),
        ..FakeArchive::of_service(SERVICE)
    });
    let ctx = keeping(ctx, &vault);

    let restoration = restored(&ctx).await;

    assert_eq!(restoration, Err(CLAIM_UNFORGOTTEN));
    assert!(vault.extractions().is_empty());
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
        let locks = Arc::new(lemonfiber_fixtures::remembering::Remembering::default());
        let ctx = recorded("restore-claimed-unwritable", &vault)
            .with_filesystem(locks as Arc<dyn crate::ports::FileSystem>);
        let kept = crate::app::scheduled::records(&ctx).unwrap_or_default();
        assert!(std::fs::create_dir_all(crate::scheduled::kept::locks(&kept)).is_ok());
        let unwritable = Unwritable::beside(&ctx);

        let restoration = restored(&ctx).await;

        drop(unwritable);
        assert_eq!(restoration, Err(CLAIM_UNFORGOTTEN));
        assert!(vault.extractions().is_empty(), "nothing was unpacked");
    }
}
