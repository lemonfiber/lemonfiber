//! Replacing one version of a plugin with another, or putting the old one back.

use super::*;

/// The whole of an update that holds: the new version is on, and the record names it.
/// The installed version's container came off before the new one went on, and the
/// document the stack reads is the new version's.
#[tokio::test]
async fn an_update_that_holds_leaves_the_machine_on_the_new_version() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-held", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-held", PROVING)).await),
        Some(1)
    );
    assert!(document(&ctx).contains(PINNED));

    let done = update(updating(&ctx, &source("update-held-next", &next())).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    assert_eq!(
        done.as_ref().map(|one| one.install.awaits.clone()),
        Some(vec!["library".to_owned()]),
        "none of its forms runs here, so the new version waits for them"
    );
    assert_eq!(
        done.as_ref()
            .map(|one| (one.from.as_str(), one.to.as_str())),
        Some(("1.2.0", "1.3.0"))
    );
    assert!(done.as_ref().is_some_and(|one| one.restored.is_none()));
    assert_eq!(
        on(&ctx).await.as_deref(),
        Some("1.3.0"),
        "the record names the new one"
    );
    let now = document(&ctx);
    assert!(now.contains(REPINNED), "and the stack reads it: {now}");
    assert!(runner.ran("rm") && runner.ran("up"));
}

/// A rehearsal gives the whole account — what would go back, what would come on,
/// what it would prove and what would stop — and touches none of it.
#[tokio::test]
async fn a_rehearsed_update_is_one_account_and_touches_nothing() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("update-rehearsed", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-rehearsed", PROVING)).await),
        Some(1)
    );
    ctx.dry_run = true;
    let before = runner.seen().len();

    let would = update(updating(&ctx, &source("update-rehearsed-next", &next())).await);

    assert!(would.as_ref().is_some_and(|one| one.went_back.rehearsed
        && !one.went_back.reversed.is_empty()
        && !one.install.changes.is_empty()
        && !one.install.proofs.is_empty()
        && one.interrupts == ["komga"]
        && !one.install.recorded
        && one.restored.is_none()));
    assert_eq!(
        runner.seen().len(),
        before,
        "nothing was asked of the engine"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(document(&ctx).contains(PINNED), "and nothing moved");
}

/// A new version whose proof does not hold goes back, and the one it replaced is put
/// back on from its record: the machine is on the old version, not between the two,
/// and the report says so.
#[tokio::test]
async fn an_update_whose_proof_does_not_hold_leaves_the_machine_on_the_old_version() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving("update-unproved", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-unproved", PROVING)).await),
        Some(1)
    );
    ctx = ctx.with_http(answering(503));

    let failed = update(updating(&ctx, &source("update-unproved-next", &next())).await);

    assert!(failed.as_ref().is_some_and(|one| !one.install.recorded
        && one.install.reversed.is_some()
        && one.stopped.is_none()));
    assert_eq!(
        failed.and_then(|one| one.restored),
        Some(crate::plugin::Restored {
            version: "1.2.0".to_owned(),
            placed: true,
            running: true,
        })
    );
    assert_eq!(
        on(&ctx).await.as_deref(),
        Some("1.2.0"),
        "the record never moved"
    );
    let now = document(&ctx);
    assert!(
        now.contains(PINNED) && !now.contains(REPINNED),
        "and the stack reads the old version again: {now}"
    );
}

/// A new version that will not start is stopped before its proofs are asked, and
/// says why. Here the engine refuses every start, so the old one's files come back
/// and its container does not — which the report says, rather than calling it back.
#[tokio::test]
async fn an_update_that_will_not_start_says_what_the_old_version_came_back_as() {
    let mut ctx = proving(
        "update-unstarted",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-unstarted", PROVING)).await),
        Some(1)
    );
    ctx.seams.runner = Keyed::answering(vec![("up", Ok(engine_refused("no")))], Ok(spoke("")));

    let failed = update(updating(&ctx, &source("update-unstarted-next", &next())).await);

    assert!(failed
        .as_ref()
        .and_then(|one| one.stopped.as_deref())
        .is_some_and(|why| why.contains("refused to start")));
    assert_eq!(
        failed
            .and_then(|one| one.restored)
            .map(|back| (back.placed, back.running)),
        Some((true, false)),
        "its files are back and its container is not running"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// A disk that refuses partway through the old version going back does not leave the
/// machine between the two: the new one is never put on, the old one is put back on,
/// and the report says what stopped it.
#[cfg(unix)]
#[tokio::test]
async fn an_update_whose_old_version_will_not_come_fully_off_puts_it_back() {
    use std::os::unix::fs::PermissionsExt as _;

    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-held-fast", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-held-fast", PROVING)).await),
        Some(1)
    );
    // The directory the plugin's own configuration directory sits in, made unwritable,
    // so the one entry an empty directory can still be refused on is refused.
    let config = stack_of(&ctx).join("config");
    let locked = std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o500));

    let failed = update(updating(&ctx, &source("update-held-fast-next", &next())).await);

    let _ = std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700));
    assert!(locked.is_ok());
    assert!(failed.as_ref().is_some_and(|one| !one.install.recorded
        && one.install.reversed.is_none()
        && one
            .stopped
            .as_deref()
            .is_some_and(|why| why.contains("could not be taken fully off"))));
    assert_eq!(
        failed
            .and_then(|one| one.restored)
            .map(|back| (back.placed, back.running)),
        Some((true, true))
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(
        document(&ctx).contains(PINNED),
        "the old version's document is back"
    );
}

/// Where the installed version's containers will not come off, nothing else is
/// touched: the refusal says the old version is still installed, and it is.
#[tokio::test]
async fn an_update_whose_old_version_will_not_stop_changes_nothing() {
    let mut ctx = proving(
        "update-stuck",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-stuck", PROVING)).await),
        Some(1)
    );
    ctx.seams.runner = Keyed::answering(vec![("rm", Ok(engine_refused("no")))], Ok(spoke("")));

    let (code, said) = refused(updating(&ctx, &source("update-stuck-next", &next())).await);

    assert_eq!(code, "PLUGIN-12");
    assert!(said.contains("still installed"), "{said}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(
        document(&ctx).contains(PINNED),
        "its files are where they were"
    );
}

/// An update needs a version to replace, and a plugin with none is refused naming
/// the verb that would do what was meant.
#[tokio::test]
async fn updating_what_is_not_installed_is_refused_naming_the_install() {
    let ctx = proving(
        "update-nothing",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let (code, _) = refused(updating(&ctx, &source("update-nothing", &next())).await);
    assert_eq!(code, "PLUGIN-11");
    assert!(!record_of(&ctx).exists());
}

/// The rollback layer's refusal comes before anything is taken, as a removal's does:
/// an update that heard it after stopping the container would leave the version the
/// record names with nothing of it running.
#[tokio::test]
async fn a_drifted_setting_refuses_the_update_before_anything_is_taken() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-drifted", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-drifted", PROVING)).await),
        Some(1)
    );
    let key = "LEMONFIBER_PLUGIN_TEST_KEY";
    journal_a_set(&ctx, "plugin komga", key, "what the plugin wrote");
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|file| crate::config::store::set(file, key, "what the operator wrote"));

    let (code, _) = refused(updating(&ctx, &source("update-drifted-next", &next())).await);

    assert_eq!(code, "UNDO-3");
    assert!(!runner.ran("rm"), "nothing was taken");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// The next version, with a second service beside the first.
fn next_with_a_second_service() -> String {
    next().replace(
        "\n[[proof]]",
        r#"
[[service]]
id          = "komga-stats"
name        = "Komga statistics"
image       = "example.invalid/komga-stats"
digest      = "sha256:6f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
port        = 25601
bind        = "loopback"
criticality = "enhancing"
config_path = "/app/data"

[[proof]]
service = "komga""#,
    )
}

/// A write the new version cannot make stops it before it is started, says which,
/// and the old version is put back on.
#[tokio::test]
async fn an_update_whose_new_version_will_not_land_puts_the_old_one_back() {
    let ctx = proving(
        "update-unwritten",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-unwritten", PROVING)).await),
        Some(1)
    );
    // Where the new service's configuration directory would go, a file of somebody
    // else's — which the new version must not remove and cannot write through.
    let blocking = stack_of(&ctx).join("config/komga-stats");
    assert!(std::fs::write(&blocking, "somebody else's").is_ok());

    let failed = update(
        updating(
            &ctx,
            &source("update-unwritten-next", &next_with_a_second_service()),
        )
        .await,
    );

    assert!(failed.as_ref().is_some_and(|one| one.stopped.is_some()
        && one.install.reversed.is_some()
        && !one.install.recorded));
    assert_eq!(
        failed
            .and_then(|one| one.restored)
            .map(|back| (back.placed, back.running)),
        Some((true, true))
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(blocking.is_file(), "and what was in the way is untouched");
}

/// An engine that cannot be run at all stops the new version too, and the reason
/// is the engine's own words.
#[tokio::test]
async fn an_update_with_no_engine_to_start_it_says_so() {
    let mut ctx = proving(
        "update-no-engine",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-no-engine", PROVING)).await),
        Some(1)
    );
    ctx.seams.runner = Keyed::answering(
        vec![(
            "up",
            Err(lemonfiber_ports::process::Failure::NotFound {
                program: "docker".to_owned(),
            }),
        )],
        Ok(spoke("")),
    );

    let failed = update(updating(&ctx, &source("update-no-engine-next", &next())).await);

    assert!(failed
        .and_then(|one| one.stopped)
        .is_some_and(|why| why.contains("docker was not found")));
}

#[tokio::test]
async fn an_update_whose_networks_cannot_be_made_stops_and_starts_nothing_back() {
    let mut ctx = proving(
        "update-unnetworked",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-unnetworked", PROVING)).await),
        Some(1)
    );
    ctx.seams.networks = lemonfiber_fixtures::networked::Networked::unmaking(Vec::new())
        as Arc<dyn lemonfiber_ports::docker::Networks>;

    let failed = update(updating(&ctx, &source("update-unnetworked-next", &next())).await);

    assert!(
        failed
            .as_ref()
            .and_then(|one| one.stopped.as_deref())
            .is_some_and(|why| why.contains("could not be created")),
        "{failed:?}"
    );
}

/// A new version that holds its own proofs and breaks the stack's checks does not
/// hold, for the reason an install that did would not: what it broke is said in its
/// own account, and the version it replaced is put back on.
#[tokio::test]
async fn an_update_that_breaks_the_stack_puts_the_old_version_back() {
    let mut ctx = proving(
        "update-collateral",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-collateral", PROVING)).await),
        Some(1)
    );
    ctx.seams.runner = losing("version");

    let failed = update(updating(&ctx, &source("update-collateral-next", &next())).await);

    assert!(failed.as_ref().is_some_and(|one| one.stopped.is_none()
        && one
            .install
            .verified
            .as_ref()
            .is_some_and(|checked| !checked.held())));
    assert!(failed.is_some_and(|one| one.restored.is_some()));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// A record that cannot be rewritten stops an update that otherwise held, and the
/// version it replaced is put back on rather than left under a record that names
/// it with the new one running.
#[tokio::test]
async fn an_update_whose_record_cannot_be_written_puts_the_old_version_back() {
    let ctx = proving(
        "update-unrecordable",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-unrecordable", PROVING)).await),
        Some(1)
    );
    let register = record_of(&ctx);
    let locked = unrewritable(&register);

    let failed = update(updating(&ctx, &source("update-unrecordable-next", &next())).await);

    let _ = std::fs::remove_dir_all(staging_of(&register));
    assert!(locked);
    assert!(failed.as_ref().is_some_and(|one| one
        .stopped
        .as_deref()
        .is_some_and(|why| why.contains("record of what is installed could not be written"))));
    assert!(failed.is_some_and(|one| one.restored.is_some()));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// A grant the version being replaced holds and the new one does not ask is journalled as
/// ended, and an update that cannot journal it is stopped and the old version put back on.
#[tokio::test]
async fn an_update_whose_ended_grant_cannot_be_journalled_puts_the_old_version_back() {
    let mut ctx = proving(
        "update-unjournalled",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-unjournalled", PROVING)).await),
        Some(1)
    );
    let mut register =
        crate::app::plugins::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    assert!(register.regrant("komga", &crate::test_support::a_grant(), true));
    assert!(std::fs::write(
        record_of(&ctx),
        serde_json::to_string(&register).unwrap_or_default()
    )
    .is_ok());
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    ctx.seams.runner = {
        let journal = journal.clone();
        Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
            let _ = unrewritable(&journal);
        }))
    };

    let failed = update(updating(&ctx, &source("update-unjournalled-next", &next())).await);

    let _ = std::fs::remove_dir_all(staging_of(&journal));
    assert!(failed
        .as_ref()
        .is_some_and(|one| one.stopped.is_some() && !one.install.recorded));
    assert!(failed.is_some_and(|one| one.restored.is_some()));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// The refusals an update gives before anything moves, each its own: a source this
/// build cannot read, a machine with no stack, and a stack that cannot be read.
#[tokio::test]
async fn an_update_refuses_before_anything_moves_for_what_it_cannot_read() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-refusals", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-refusals", PROVING)).await),
        Some(1)
    );
    let before = runner.seen().len();

    let empty_scratch = lemonfiber_fixtures::scratch::Scratch::named("update-empty");
    let empty = empty_scratch.to_path_buf();
    let _ = std::fs::create_dir_all(&empty);
    assert_eq!(refusal(updating(&ctx, &empty).await), "PLUGIN-2");

    let blind = a_context()
        .holding(empty_scratch)
        .over(crate::test_support::nowhere())
        .settings(ctx.settings.clone())
        .build();
    assert_eq!(
        refusal(updating(&blind, &source("update-refusals-next", &next())).await),
        crate::error::codes::stack::STACK_UNREADABLE.to_string()
    );

    let mut stackless = ctx;
    stackless.settings.stack_dir = None;
    stackless.stack = crate::test_support::embedded();
    assert_eq!(
        refusal(updating(&stackless, &source("update-refusals-next", &next())).await),
        "PLUGIN-6"
    );
    assert_eq!(
        runner.seen().len(),
        before,
        "nothing was asked of the engine"
    );
    assert_eq!(on(&stackless).await.as_deref(), Some("1.2.0"));
}

/// A rehearsal is refused for drift exactly as the real run is, because it asks the
/// same judgement.
#[tokio::test]
async fn a_rehearsed_update_is_refused_for_drift_as_the_real_one_is() {
    let mut ctx = proving(
        "update-drifted-rehearsed",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("update-drifted-rehearsed", PROVING)).await),
        Some(1)
    );
    let key = "LEMONFIBER_PLUGIN_TEST_KEY";
    journal_a_set(&ctx, "plugin komga", key, "what the plugin wrote");
    let _ = ctx
        .settings
        .env_file
        .as_deref()
        .map(|file| crate::config::store::set(file, key, "what the operator wrote"));
    ctx.dry_run = true;

    assert_eq!(
        refusal(updating(&ctx, &source("update-drifted-rehearsed-next", &next())).await),
        "UNDO-3"
    );
}

/// An answer naming a reading other than the one standing now changes nothing: the
/// version installed stays on, and the record still names it.
#[tokio::test]
async fn an_update_answering_a_reading_that_moved_changes_nothing() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-moved", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-moved", PROVING)).await),
        Some(1)
    );
    let plugin = source("update-moved-next", &next());
    let asked = Asked::Update {
        signers: Vec::new(),
        plugin: "komga".to_owned(),
        source: crate::plugin::Source::Path(plugin.to_path_buf()),
        consent: stale(),
    };
    assert_eq!(refusal(plugins(&ctx, &asked).await), "PLUGIN-25");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(
        document(&ctx).contains(PINNED),
        "its files are where they were"
    );
}

/// An update names the plugin it replaces, and a source holding another plugin is
/// refused naming both, before anything is read of the machine.
#[tokio::test]
async fn an_update_whose_source_holds_another_plugin_is_refused_naming_both() {
    let ctx = ctx("update-another");
    let plugin = source("update-another", &next());
    let asked = Asked::Update {
        signers: Vec::new(),
        plugin: "kavita".to_owned(),
        source: crate::plugin::Source::Path(plugin.to_path_buf()),
        consent: super::super::Consent::default(),
    };
    let refusal = plugins(&ctx, &asked).await.err();
    assert_eq!(
        refusal.as_ref().map(|problem| problem.code.to_string()),
        Some("PLUGIN-27".to_owned())
    );
    assert!(
        refusal.is_some_and(|problem| problem.summary.contains("holds komga, not kavita")),
        "it names both"
    );
    assert!(!record_of(&ctx).exists());
}

/// An update whose new version would publish on a port another plugin holds is refused
/// before anything moves.
#[tokio::test]
async fn an_update_onto_a_port_another_plugin_holds_is_refused() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-occupied", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-occupied", PROVING)).await),
        Some(1)
    );
    let other = PROVING
        .replace("\"komga\"", "\"kavita\"")
        .replace("25600", "25601");
    assert_eq!(
        counted(installing(&ctx, &source("update-occupied-other", &other)).await),
        Some(2)
    );
    let next = PROVING
        .replace("version     = \"1.2.0\"", "version     = \"1.3.0\"")
        .replace("25600", "25601");

    let refused = updating(&ctx, &source("update-occupied-next", &next))
        .await
        .err();

    assert_eq!(
        refused.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("PLUGIN-28")
    );
    assert!(refused
        .as_ref()
        .and_then(|one| one.detail.as_deref())
        .is_some_and(|detail| detail.contains("kavita")));
}

/// An update to a version naming an in-process adapter is refused as the install would
/// be, naming the field, and the installed version stays on.
#[tokio::test]
async fn an_update_to_a_version_naming_an_in_process_adapter_is_refused() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-in-process", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-in-process", PROVING)).await),
        Some(1)
    );
    let before = runner.seen().len();
    let adapted = next().replace(
        r#"config_path = "/app/data""#,
        "config_path = \"/app/data\"\napi         = { kind = \"servarr\", key_source = \
         \"config-xml\", path = \"/app/data/config.xml\", version = 3 }",
    );
    assert_ne!(adapted, next());

    let refused = updating(&ctx, &source("update-in-process-next", &adapted))
        .await
        .err()
        .map(|problem| (problem.code.to_string(), problem.detail.unwrap_or_default()))
        .unwrap_or_default();

    assert_eq!(refused.0, "PLUGIN-2");
    assert!(
        refused.1.contains("service komga.api") && refused.1.contains("no such field"),
        "{}",
        refused.1
    );
    assert_eq!(
        runner.seen().len(),
        before,
        "nothing was asked of the engine"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// An update to a version whose one service would guard the egress is refused as the
/// install would be, naming the field, and the installed version stays on.
#[tokio::test]
async fn an_update_to_a_version_whose_one_service_guards_the_egress_is_refused() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-egress-guard", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-egress-guard", PROVING)).await),
        Some(1)
    );
    let before = runner.seen().len();
    let guarding = next().replace(
        r#"config_path = "/app/data""#,
        "config_path = \"/app/data\"\nprovides    = [\"network.egress-guard\"]\nshape       = \
         \"egress-guard\"",
    );
    assert_ne!(guarding, next());

    let refused = updating(&ctx, &source("update-egress-guard-next", &guarding))
        .await
        .err()
        .map(|problem| (problem.code.to_string(), problem.detail.unwrap_or_default()))
        .unwrap_or_default();

    assert_eq!(refused.0, "PLUGIN-3");
    assert!(refused.1.contains("service komga.shape"), "{}", refused.1);
    assert_eq!(
        runner.seen().len(),
        before,
        "nothing was asked of the engine"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}

/// A new version over a directory reached through a link is not started, and neither is
/// the old one put back over it.
#[cfg(unix)]
#[tokio::test]
async fn an_update_over_a_linked_directory_starts_neither_version() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-linked", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-linked", PROVING)).await),
        Some(1)
    );
    let before = runner.seen().len();
    lemonfiber_fixtures::scratch::linked_away(
        &crate::app::project::directory(&ctx).unwrap_or_default(),
        "navidrome",
    );

    let done = update(updating(&ctx, &source("update-linked-next", &next())).await);

    assert!(done
        .as_ref()
        .and_then(|one| one.restored.as_ref())
        .is_some_and(|restored| !restored.running));
    assert!(
        !runner
            .seen()
            .iter()
            .skip(before)
            .any(|argv| argv.iter().any(|word| word == "up")),
        "{:?}",
        runner.seen()
    );
}

/// An update to a version whose service is held back for a value only the operator gives
/// does not start it and does not ask its proofs: the new version is recorded owing them.
#[tokio::test]
async fn an_update_to_a_held_back_version_starts_nothing_new_and_owes_its_proofs() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-owed", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-owed", PROVING)).await),
        Some(1)
    );
    let upped = || {
        runner
            .seen()
            .into_iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count()
    };
    let before = upped();
    let held = next().replace(
        "[[proof]]",
        "[service.env]\nKOMGA_TOKEN = { setting = \"komga:token\", default = \"\", recorded_with = \
         \"0000\" }\n\n[[proof]]",
    );

    let done = update(updating(&ctx, &source("update-owed-next", &held)).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    assert_eq!(upped(), before, "the held-back version was not started");
    let owed = report(reading(&ctx).await).map(|one| {
        one.installed
            .into_iter()
            .map(|installed| (installed.version, installed.owed))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        owed,
        Some(vec![("1.3.0".to_owned(), vec!["answers".to_owned()])])
    );
}

/// How many starts an update of the `name` install, whose new version does not hold, ran,
/// the old version owing its proof where `owed`, and what the old version came back as.
async fn put_back(name: &str, owed: bool) -> (usize, Option<(String, bool)>) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving(name, runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source(name, PROVING)).await),
        Some(1)
    );
    if owed {
        let mut register =
            crate::app::plugins::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
        register.owing("komga", |owed| *owed = vec!["answers".to_owned()]);
        assert!(
            crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register)
                .is_ok()
        );
    }
    ctx = ctx.with_http(answering(503));
    let upped = || {
        runner
            .seen()
            .into_iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count()
    };
    let before = upped();
    let failed = update(updating(&ctx, &source(&format!("{name}-next"), &next())).await);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    (
        upped() - before,
        failed
            .and_then(|one| one.restored)
            .map(|one| (one.version, one.placed)),
    )
}

/// An update whose new version does not hold puts the old one back without starting a
/// service the old one owes a proof: it stays held back until that proof holds.
#[tokio::test]
async fn an_update_put_back_starts_no_service_its_old_version_owes_a_proof() {
    let (owing, restored) = put_back("update-owed-back", true).await;
    let (paid, _) = put_back("update-paid-back", false).await;

    assert_eq!(restored, Some(("1.2.0".to_owned(), true)));
    assert_eq!(
        owing + 1,
        paid,
        "the old version's owed service was not started"
    );
}

/// `manifest` with its service standing in for a mirror it reaches and told the mirror's
/// address in `MIRROR_URL` while it is recorded.
fn told(manifest: &str) -> String {
    manifest.replace(
        "takes_data  = true\n",
        "takes_data  = true\nstand_ins   = { \"mirror.komga.org\" = \"mirror.json\" }\n\
         stand_in_env = { MIRROR_URL = \"mirror.komga.org\" }\n",
    )
}

/// A source of `manifest` with the stand-in its service names beside it.
fn told_source(named: &str, manifest: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = source(named, &told(manifest));
    let _ = std::fs::write(
        at.join("mirror.json"),
        r#"{ "port": 80, "tls": false, "headers": {}, "answers": [] }"#,
    );
    at
}

/// A variable a manifest names for a stand-in's address is set in a recording alone: the
/// install and the update that follows write the service without it.
#[tokio::test]
async fn an_install_and_an_update_write_no_variable_told_a_stand_in_s_address() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-told", runner, answering(200));
    assert_eq!(
        counted(installing(&ctx, &told_source("update-told", PROVING)).await),
        Some(1)
    );
    let installed = document(&ctx);
    assert!(installed.contains(PINNED), "{installed}");
    assert!(!installed.contains("MIRROR_URL"), "{installed}");

    let done = update(updating(&ctx, &told_source("update-told-next", &next())).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    let updated = document(&ctx);
    assert!(updated.contains(REPINNED), "{updated}");
    assert!(!updated.contains("MIRROR_URL"), "{updated}");
}
