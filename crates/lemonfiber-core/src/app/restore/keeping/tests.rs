use std::path::Path;
use std::sync::Arc;

use super::{foretold, kept, First};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::Ctx;
use crate::backup::{Grounds, Scope};
use crate::error::codes::restore::NOT_BACKED_UP;

/// A stopped run over `vault`, with files of its own for `service`.
fn machine(vault: &Arc<FakeArchive>, service: &str) -> Ctx {
    let ctx = crate::test_support::a_context()
        .trees(lemonfiber_fixtures::handing::Handing::willing())
        .build();
    let mut ctx = keeping_apart(ctx, vault);
    let Some(paths) = ctx.archives.as_ref().map(|kept| kept.paths.clone()) else {
        unreachable!("the run keeps its archives somewhere")
    };
    ctx.settings.stack_dir = Some(paths.stack());
    let own = Grounds::of(&ctx, &paths).service(service);
    assert!(std::fs::create_dir_all(&own).is_ok());
    assert!(std::fs::write(own.join("config.xml"), "theirs").is_ok());
    ctx
}

/// `ctx`, its archives kept where they were and written by `vault`.
fn over(mut ctx: Ctx, vault: &Arc<FakeArchive>) -> Ctx {
    if let Some(kept) = &mut ctx.archives {
        kept.vault = Arc::clone(vault) as Arc<dyn crate::archive::Vault>;
    }
    ctx
}

/// Each place a copy of `service` is taken from on `ctx`.
fn beneath(ctx: &Ctx, service: &str) -> Vec<std::path::PathBuf> {
    let scope = Scope::Service {
        name: service.to_owned(),
    };
    let grounds = ctx
        .archives
        .as_ref()
        .map(|kept| Grounds::of(ctx, &kept.paths));
    grounds.map_or_else(Vec::new, |grounds| {
        let services = crate::backup::plan(&grounds, &scope, &[]).services;
        let directories = services.into_iter().flat_map(|one| one.directories);
        directories.map(|item| item.source).collect()
    })
}

/// The archive restored from.
fn archive() -> &'static Path {
    Path::new("/backups/lemonfiber-sonarr-1.tar.gz")
}

/// A disk with no room for a backup, however little it holds.
fn cramped() -> FakeArchive {
    let mut vault = FakeArchive::of_service("sonarr");
    vault.space = Ok(crate::archive::Space {
        needed: 10,
        available: 0,
    });
    vault
}

#[tokio::test]
async fn what_a_restore_replaces_is_backed_up_first_and_said_beforehand() {
    let vault = Arc::new(FakeArchive::of_service("sonarr"));
    let ctx = machine(&vault, "sonarr");
    let scope = Scope::Service {
        name: "sonarr".to_owned(),
    };

    let would = foretold(&ctx, archive(), &scope, &["sonarr".to_owned()]).await;
    assert!(would.unbacked.is_none(), "{would:?}");
    let protects = would.keeps_first.map(|first| first.protects);
    assert_eq!(protects, Some(None));
    assert!(vault.writes().is_empty(), "it is only said");

    let made = kept(&ctx, archive(), &scope, None).await;
    let name = made.ok().and_then(|made| made.name().map(str::to_owned));
    assert!(name.is_some_and(|name| name.starts_with("lemonfiber-sonarr-")));
    assert_eq!(vault.writes().len(), 1);
}

/// A service whose directory is gone holds nothing to keep, whatever ran there before.
#[tokio::test]
async fn where_nothing_is_there_no_backup_is_made_and_nothing_is_refused() {
    let settled = machine(&Arc::new(FakeArchive::roomy()), "sonarr");
    let vault = Arc::new(FakeArchive {
        absent: beneath(&settled, "radarr"),
        ..FakeArchive::of_service("radarr")
    });
    let ctx = over(settled, &vault);
    let scope = Scope::Service {
        name: "radarr".to_owned(),
    };
    let would = foretold(&ctx, archive(), &scope, &["radarr".to_owned()]).await;
    assert!(would.keeps_first.is_none() && would.unbacked.is_none());
    let made = kept(&ctx, archive(), &scope, None).await;
    assert_eq!(made.ok(), Some(First::Nothing));
}

/// Without room for that backup a restore is refused, and goes on only under the word given for
/// that very reason and loss.
#[tokio::test]
async fn without_room_a_restore_goes_on_only_where_that_very_loss_is_agreed_to() {
    let vault = Arc::new(cramped());
    let ctx = machine(&vault, "sonarr");
    let scope = Scope::Service {
        name: "sonarr".to_owned(),
    };

    let would = foretold(&ctx, archive(), &scope, &["sonarr".to_owned()]).await;
    let Some(unbacked) = would.unbacked else {
        unreachable!("there is no room for it")
    };
    assert_eq!(unbacked.loses, ["sonarr"]);
    assert!(unbacked.why.contains("room"), "{}", unbacked.why);

    for without in [None, Some("another")] {
        let refused = kept(&ctx, archive(), &scope, without).await.err();
        assert_eq!(refused.as_ref().map(|why| why.code), Some(NOT_BACKED_UP));
        let ways: Vec<String> = refused
            .into_iter()
            .flat_map(|why| why.remedies)
            .filter_map(|one| one.detail)
            .collect();
        let agreed = format!("--without-backup {}", unbacked.agreement);
        assert_eq!(ways, [agreed]);
    }
    let agreed = Some(unbacked.agreement.as_str());
    let went_on = kept(&ctx, archive(), &scope, agreed).await;
    assert_eq!(went_on.ok(), Some(First::Without));
    assert!(vault.writes().is_empty());

    let whole = foretold(&ctx, archive(), &Scope::WholeStack, &[]).await;
    let loses = whole.unbacked.map(|one| one.loses).unwrap_or_default();
    assert!(loses.contains(&"sonarr".to_owned()) && loses.len() == 2);
}

/// What was taken from another project goes back into none of this stack's services.
#[test]
fn a_restore_of_what_was_there_before_puts_no_service_back() {
    let ctx = machine(&Arc::new(FakeArchive::roomy()), "sonarr");
    let Some(archives) = &ctx.archives else {
        unreachable!("the run keeps its archives somewhere")
    };
    let of = |scope: &Scope| super::super::put_back_of(&ctx, archives, scope);
    assert!(of(&Scope::existing("theirs", &[])).is_empty());
    assert_eq!(of(&Scope::WholeStack), ["sonarr"]);
}
