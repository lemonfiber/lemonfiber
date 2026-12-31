//! A choice of filler regenerates the project in the same journalled change.

use super::{agreed, ctx, fill};
use crate::journal::{Change, Kind};
use crate::wiring::FILLS_KEY;

/// A media server a plugin brought, recorded as installed beside every plugin recorded
/// before, with the project written as lemonfiber last wrote it; answers where the
/// project is.
fn a_plugin_media_server(ctx: &crate::app::Ctx) -> std::path::PathBuf {
    a_plugin_media_server_as(ctx, |_| ())
}

/// The same, its media server changed by `change` first.
pub(super) fn a_plugin_media_server_as(
    ctx: &crate::app::Ctx,
    change: impl FnOnce(&mut crate::plugin::Placed),
) -> std::path::PathBuf {
    let mut server = crate::test_support::a_placed("server", &["identity.source"], Some(8097));
    change(&mut server);
    recorded_as_installed(
        ctx,
        crate::test_support::an_installed("serving", vec![server]),
    )
}

/// `installed` recorded as installed beside every plugin recorded before, with the project
/// written as lemonfiber last wrote it; answers where the project is.
fn recorded_as_installed(
    ctx: &crate::app::Ctx,
    installed: crate::plugin::Installed,
) -> std::path::PathBuf {
    let mut register =
        crate::app::plugins::read(ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    assert!(register.record(installed).is_ok());
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(ctx).as_deref(), &register).is_ok()
    );
    let generated = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .map(|manifest| crate::app::project::current(ctx, &manifest, register.installed()).text)
        .unwrap_or_default();
    assert!(crate::app::project::kept(ctx, &generated).is_ok());
    crate::app::project::path(ctx).unwrap_or_default()
}

/// Every change the journal holds.
pub(super) fn journal(ctx: &crate::app::Ctx) -> Vec<Change> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default()
}

/// What the project holds.
fn read(project: &std::path::Path) -> String {
    std::fs::read_to_string(project).unwrap_or_default()
}

/// The project the choices in `chosen` would regenerate, as the wiring would write it.
fn regenerated(
    ctx: &crate::app::Ctx,
    chosen: &str,
) -> Result<Vec<crate::app::plugins::writing::Overwrite>, Box<crate::error::Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(crate::error::Diagnose::problem(&why)))?;
    let register = crate::app::plugins::read(ctx)?;
    crate::app::plugins::writing::regenerated(
        ctx,
        &manifest,
        &register,
        &crate::wiring::Chosen::read(Some(chosen)),
        &crate::settings::Resolved::of(ctx, Some(&manifest), register.installed()),
    )
}

/// Choosing a plugin's media server journals the setting and one rewrite of the project,
/// and nothing else; choosing the stack's next rewrites it once more, over what the first
/// choice wrote.
#[tokio::test]
async fn a_choice_journals_the_setting_and_one_rewrite_of_the_project_and_nothing_else() {
    let (ctx, _) = ctx("regenerated");
    let project = a_plugin_media_server(&ctx);
    let before = read(&project);

    let chosen = agreed(&ctx, fill("identity.source", "server")).await.ok();

    assert_eq!(chosen.map(|report| report.applied), Some(true));
    let written = read(&project);
    assert_ne!(written, before);
    let changes = journal(&ctx);
    let rewrites: Vec<&Change> = changes
        .iter()
        .filter(|change| matches!(change.kind, Kind::Rewritten { .. }))
        .collect();
    assert!(
        matches!(rewrites.as_slice(), [one] if matches!(&one.kind,
            Kind::Rewritten { path, previous, .. }
                if *path == project.display().to_string() && *previous == before)),
        "{rewrites:?}"
    );
    assert!(changes.iter().all(|change| match &change.kind {
        Kind::Set { key, .. } => key == FILLS_KEY,
        Kind::Rewritten { .. } => true,
        _ => false,
    }));
    assert!(changes
        .iter()
        .all(|change| change.operation == crate::wiring::OPERATION));

    let back = agreed(&ctx, fill("identity.source", "jellyfin")).await.ok();

    assert_eq!(back.map(|report| report.applied), Some(true));
    let rewrites: Vec<Change> = journal(&ctx)
        .into_iter()
        .filter(|change| matches!(change.kind, Kind::Rewritten { .. }))
        .collect();
    assert!(
        matches!(rewrites.as_slice(), [_, again] if matches!(&again.kind,
            Kind::Rewritten { previous, .. } if *previous == written)),
        "{rewrites:?}"
    );
    assert_ne!(read(&project), written);
}

/// The networks of the project the engine holds for the door's ask of a media server.
async fn asked_of_a_media_server(ctx: &crate::app::Ctx) -> Vec<String> {
    let held = ctx.seams.networks.networks("lemonfiber").await;
    held.unwrap_or_default()
        .into_iter()
        .map(|network| network.declared)
        .filter(|declared| declared.starts_with("ask__door__media.serve__"))
        .collect()
}

/// Choose `service` for `capability` on a machine of its own named `name`, running with
/// `installed` beside the stack on an engine holding every network of the project and a
/// fence's rules, and hold what the choice journalled as written to what the next start
/// writes; the networks the engine held for the door's ask of a media server before and
/// after.
async fn chosen_while_running(
    name: &str,
    installed: crate::plugin::Installed,
    (capability, service): (&str, &str),
) -> [Vec<String>; 2] {
    let (ctx, _) = ctx(name);
    recorded_as_installed(&ctx, installed);
    let register =
        crate::app::plugins::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    crate::test_support::fencing::kept_for(&ctx, &directory, register.installed());
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack a test stands on reads");
    };
    let networked = async || {
        let topology = crate::app::project::topology(&ctx, &manifest).unwrap_or_default();
        let made = crate::app::project::networks_ensured(&ctx, &topology).await;
        assert!(made.is_ok(), "{name}: {:?}", made.err());
        crate::app::project::current(&ctx, &manifest, register.installed())
    };
    let before = networked().await;
    assert!(before.unfenced.is_empty(), "{name}: {:?}", before.unfenced);
    assert!(crate::app::project::kept(&ctx, &before.text).is_ok());
    let held = asked_of_a_media_server(&ctx).await;

    let chosen = agreed(&ctx, fill(capability, service)).await.ok();

    assert_eq!(chosen.map(|report| report.applied), Some(true), "{name}");
    let after = asked_of_a_media_server(&ctx).await;
    let started = networked().await;
    assert_ne!(started.text, before.text, "{name}");
    assert!(
        started.unfenced.is_empty(),
        "{name}: {:?}",
        started.unfenced
    );
    let written: Vec<u32> = journal(&ctx)
        .iter()
        .filter_map(|change| match &change.kind {
            Kind::Rewritten { written, .. } => Some(*written),
            _ => None,
        })
        .collect();
    assert_eq!(
        written,
        [crate::materialised::checksum(started.text.as_bytes())],
        "{name}"
    );
    [held, after]
}

/// A choice moving a fenced service onto a network the engine has not been asked for makes
/// that network first, so what it journals as written is what the next start writes and
/// undoing the choice is not refused over it.
#[tokio::test]
async fn a_choice_moving_a_fenced_service_writes_the_project_the_next_start_writes() {
    let server = crate::test_support::a_placed("server", &["identity.source"], Some(8097));
    let [before, after] = chosen_while_running(
        "fenced-choice",
        crate::test_support::an_installed("serving", vec![server]),
        ("identity.source", "server"),
    )
    .await;

    assert_eq!(before, after);
}

/// Two guards claim the client until one is chosen, so nothing about it was asked of the
/// engine before: the choice asks, and writes the client waiting inside the guard's network.
#[tokio::test]
async fn a_choice_of_a_guard_asks_the_engine_what_the_client_it_takes_in_needs() {
    use crate::test_support::egress;
    let ctx = egress::sheltering(
        "guard-chosen",
        lemonfiber_fixtures::support::Reporting::absent(),
    )
    .with_images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()));
    let mut guard = egress::guard();
    for placed in &mut guard.services {
        placed.shape = Some(crate::plugin::Shape::EgressGuard);
    }
    let project = recorded_as_installed(&ctx, guard);
    assert!(crate::app::project::starts_answered(&ctx).is_empty());

    let filling = || fill("network.egress-guard", egress::GUARD);
    let open = [crate::project::unruled(egress::GUARD)];
    let reading = super::super::substituting(&ctx, &filling()).await.ok();
    assert!(reading.is_some_and(|report| !report.applied && report.guarded_alone == open));

    let chosen = agreed(&ctx, filling()).await.ok();

    assert_eq!(chosen.map(|report| report.applied), Some(true));
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the embedded stack reads");
    };
    let register = crate::app::plugins::read_or_empty(&ctx);
    let next = crate::app::project::current(&ctx, &manifest, register.installed());
    assert!(
        !next.unfenced.iter().any(|(service, _)| service == "client"),
        "{:?}",
        next.unfenced
    );
    assert_eq!(read(&project), next.text);
    assert!(next.text.contains(crate::fence::WAITING), "{}", next.text);
}

/// The door asks whichever media server is chosen on one fixed subnet, so a choice of
/// another takes the network of the one before away before it makes its own.
#[tokio::test]
async fn a_choice_of_another_media_server_moves_the_doors_fixed_subnet_to_its_network() {
    let [before, after] = chosen_while_running(
        "guarded-choice",
        crate::test_support::a_media_server_of(&["movies", "tv"]),
        ("media.serve", crate::test_support::MEDIA_ADAPTER),
    )
    .await;

    assert_eq!(before, ["ask__door__media.serve__jellyfin"]);
    assert_eq!(
        after,
        [format!(
            "ask__door__media.serve__{}",
            crate::test_support::MEDIA_ADAPTER
        )]
    );
}

/// The project a choice would write is the one it already holds, so it is written over
/// with nothing.
#[test]
fn a_choice_the_project_already_holds_writes_over_nothing() {
    let (ctx, _) = ctx("unmoved");
    a_plugin_media_server(&ctx);

    let overwrites = regenerated(&ctx, "").ok();

    assert!(overwrites.is_some_and(|overwrites| overwrites.is_empty()));
}

/// With no project written yet there is nothing to write over: the next start writes it.
#[tokio::test]
async fn with_no_project_yet_a_choice_writes_none() {
    let (ctx, _) = ctx("unwritten");
    let project = a_plugin_media_server(&ctx);
    assert!(std::fs::remove_file(&project).is_ok());

    let chosen = agreed(&ctx, fill("identity.source", "server")).await.ok();

    assert_eq!(chosen.map(|report| report.applied), Some(true));
    assert!(!project.exists());
}

/// A project somebody edited is not written over: the choice is refused, naming it, and
/// nothing is changed — not the project, and not the setting.
#[tokio::test]
async fn an_edited_project_refuses_a_choice_naming_it() {
    let (ctx, at) = ctx("edited");
    let project = a_plugin_media_server(&ctx);
    assert!(std::fs::write(&project, "services: {}\n").is_ok());

    let refused = agreed(&ctx, fill("identity.source", "server")).await.err();

    assert!(
        refused.is_some_and(|problem| problem.code.as_str() == "STACK-11"
            && problem.summary.contains(&project.display().to_string())),
        "the project is named"
    );
    assert_eq!(read(&project), "services: {}\n");
    assert_eq!(super::recorded(&at), None);
}

/// The project changing between the moment a choice reads it and the moment it writes is
/// refused, with nothing written.
#[test]
fn a_project_changed_since_the_choice_read_it_is_not_written() {
    let (ctx, _) = ctx("raced");
    let project = a_plugin_media_server(&ctx);
    let overwrites = regenerated(&ctx, "identity.source=server").unwrap_or_default();
    assert!(std::fs::write(&project, "services: {}\n").is_ok());

    let written = crate::app::plugins::writing::overwritten(
        &ctx,
        &overwrites,
        crate::app::plugins::writing::WIRING,
    );

    assert!(!overwrites.is_empty());
    assert!(written.is_err());
    assert_eq!(read(&project), "services: {}\n");
}

/// A project the machine will not let a choice write over is refused as unwritten,
/// naming it, rather than reported written.
#[cfg(unix)]
#[test]
fn a_project_that_will_not_be_written_over_is_said_unwritten() {
    use std::os::unix::fs::PermissionsExt as _;

    let (ctx, _) = ctx("unwritable-over");
    let project = a_plugin_media_server(&ctx);
    let before = read(&project);
    let overwrites = regenerated(&ctx, "identity.source=server").unwrap_or_default();
    let holding = project
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let locked = std::fs::set_permissions(&holding, std::fs::Permissions::from_mode(0o500))
        .and_then(|()| std::fs::set_permissions(&project, std::fs::Permissions::from_mode(0o400)));

    let written = crate::app::plugins::writing::overwritten(
        &ctx,
        &overwrites,
        crate::app::plugins::writing::WIRING,
    );

    let _ = std::fs::set_permissions(&holding, std::fs::Permissions::from_mode(0o700));
    let _ = std::fs::set_permissions(&project, std::fs::Permissions::from_mode(0o600));
    assert!(locked.is_ok());
    assert_eq!(
        written
            .err()
            .map(|problem| problem.code.as_str().to_owned())
            .as_deref(),
        Some("WIRE-4")
    );
    assert_eq!(read(&project), before);
}

/// The same, asked through the choice itself.
#[cfg(unix)]
#[tokio::test]
async fn a_choice_whose_project_will_not_be_written_over_is_refused_as_unwritten() {
    use std::os::unix::fs::PermissionsExt as _;

    let (ctx, _) = ctx("unwritable-choice");
    let project = a_plugin_media_server(&ctx);
    let before = read(&project);
    let holding = project
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let locked = std::fs::set_permissions(&holding, std::fs::Permissions::from_mode(0o500))
        .and_then(|()| std::fs::set_permissions(&project, std::fs::Permissions::from_mode(0o400)));

    let refused = agreed(&ctx, fill("identity.source", "server")).await.err();

    let _ = std::fs::set_permissions(&holding, std::fs::Permissions::from_mode(0o700));
    let _ = std::fs::set_permissions(&project, std::fs::Permissions::from_mode(0o600));
    assert!(locked.is_ok());
    assert_eq!(
        refused
            .map(|problem| problem.code.as_str().to_owned())
            .as_deref(),
        Some("WIRE-4")
    );
    assert_eq!(read(&project), before);
}

/// A choice that would write the project is refused, writing nothing, where a mount
/// source of a plugin's service is reached through a link.
#[cfg(unix)]
#[tokio::test]
async fn a_choice_over_a_plugin_whose_mount_source_is_a_link_writes_nothing() {
    let (ctx, _) = ctx("linked");
    let project = a_plugin_media_server_as(&ctx, |server| {
        server.fields.mount = vec![lemonfiber_manifest::container::Mount {
            from: "Caddyfile".to_owned(),
            to: "/etc/caddy/Caddyfile".to_owned(),
            ro: true,
        }];
    });
    let tree = project
        .parent()
        .map(|directory| directory.join("mounts").join("server"))
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(&tree);
    let _ = std::os::unix::fs::symlink("/etc/hostname", tree.join("Caddyfile"));
    let before = read(&project);

    let chosen = agreed(&ctx, fill("identity.source", "server")).await;

    assert!(
        chosen.is_err_and(|why| why.summary.contains("Caddyfile")),
        "the linked source is named"
    );
    assert_eq!(read(&project), before);
}

/// A choice over a data root the setting names that is refused writes no project from it,
/// and is refused naming it.
#[test]
fn a_choice_over_a_refused_data_root_is_refused_naming_it() {
    let (ctx, _) = ctx("rooted");
    let project = a_plugin_media_server(&ctx);
    let before = read(&project);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(
        crate::config::store::set(&env, crate::config::DATA_ROOT_KEY, "nfs://nas local/x").is_ok()
    );

    let refused = regenerated(&ctx, "identity.source=server")
        .err()
        .map(|problem| problem.code);

    assert_eq!(refused, Some(crate::error::codes::storage::ROOT_REFUSED));
    assert_eq!(read(&project), before);
}

/// A choice, offered, rehearsed or made, names the operator's overlay it would be merged
/// under and every service it changes, as unvetted; with no overlay it names none.
#[tokio::test]
async fn a_choice_names_the_unvetted_overlay_it_would_be_merged_under() {
    let (ctx, _) = ctx("unvetted");
    a_plugin_media_server(&ctx);
    let offered = super::substituting(&ctx, &fill("identity.source", "server"))
        .await
        .ok();
    assert_eq!(offered.and_then(|report| report.unvetted), None);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let overlay = crate::overlay::at(&env);
    assert!(std::fs::write(
        &overlay,
        "services:\n  jellyfin:\n    environment:\n      X: y\n"
    )
    .is_ok());

    let offered = super::substituting(&ctx, &fill("identity.source", "server"))
        .await
        .ok();
    let made = agreed(&ctx, fill("identity.source", "server")).await.ok();

    for report in [offered, made] {
        assert_eq!(
            report.and_then(|report| report.unvetted),
            Some(crate::model::Unvetted {
                overlay: overlay.display().to_string(),
                services: vec!["jellyfin".to_owned()],
            })
        );
    }
}
