//! A volume the engine keeps for a stack service's mount, copied once into the mount's
//! own directory before a start.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::volumed::Volumed;

use super::{journal, machine};
use crate::config::{REACH_REGISTRY_KEY, Reaching};
use crate::error::codes::life::PULL_THROTTLED;
use crate::error::codes::stack::VOLUME_NOT_COPIED;
use crate::journal::Kind;

/// The engine's name for the volume the media server's cache was kept in.
const VOLUME: &str = "lemonfiber_jellyfin_cache";

/// What the engine says of a registry's rate limit.
const LIMITED: &str = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";

/// A machine whose engine fails to fetch the image the cache is reached through over each of
/// `reasons` in turn, and what it is told.
fn unfetching(name: &str, reasons: &[&str]) -> (crate::app::Ctx, std::path::PathBuf, Arc<Heard>) {
    let (mut ctx, project) = machine(name);
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    ctx.seams.engine_volumes =
        Volumed::unfetching(reasons, &[(VOLUME, &[("kept", "state")])]) as Arc<_>;
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    (ctx, project, heard)
}

/// Copy what the machine's engine keeps, as a start does.
async fn copying(ctx: &crate::app::Ctx) -> Result<(), Box<crate::error::Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(crate::error::Diagnose::problem(&why)))?;
    super::super::copies(ctx, &manifest).await.made(ctx).await
}

/// Where the cache is kept now.
fn cache(project: &std::path::Path) -> std::path::PathBuf {
    project.join("mounts").join("jellyfin").join("cache")
}

#[tokio::test]
async fn a_volume_is_copied_into_the_empty_mount_once_and_journalled() {
    let (mut ctx, project) = machine("copied");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    let volumes = Volumed::holding(&[(VOLUME, &[("transcodes/kept", "state")])]);
    ctx.seams.engine_volumes = volumes.clone();

    let copied = copying(&ctx).await;

    assert!(copied.is_ok(), "{copied:?}");
    assert_eq!(
        std::fs::read_to_string(cache(&project).join("transcodes/kept"))
            .ok()
            .as_deref(),
        Some("state")
    );
    assert!(
        volumes
            .handed_over()
            .iter()
            .any(|(name, image)| name == VOLUME && image.contains("jellyfin"))
    );
    assert!(journal(&ctx).iter().any(|change| matches!(&change.kind,
        Kind::Copied { volume, to }
            if volume == VOLUME && *to == cache(&project).display().to_string())));

    assert!(copying(&ctx).await.is_ok());
    assert_eq!(
        volumes.handed_over().len(),
        1,
        "a mount holding something is not copied into"
    );
}

#[tokio::test]
async fn nothing_is_copied_without_a_volume_or_into_a_stack_directory_the_operator_named() {
    let (mut ctx, project) = machine("uncopied");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    assert!(copying(&ctx).await.is_ok());
    assert!(!cache(&project).exists());

    let volumes = Volumed::holding(&[(VOLUME, &[("kept", "state")])]);
    ctx.seams.engine_volumes = volumes.clone();
    ctx.stack = crate::test_support::stack();

    assert!(copying(&ctx).await.is_ok());
    assert!(volumes.handed_over().is_empty());
}

#[tokio::test]
async fn a_volume_that_cannot_be_copied_stops_the_start_naming_it() {
    let (mut ctx, project) = machine("refused-copy");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    ctx.seams.engine_volumes = Volumed::refusing(&[VOLUME]) as Arc<_>;

    let refused = copying(&ctx).await.err();

    assert!(
        refused.is_some_and(
            |problem| problem.code.as_str() == "STACK-12" && problem.summary.contains(VOLUME)
        ),
        "named and refused"
    );
}

#[tokio::test(start_paused = true)]
async fn a_volume_whose_image_is_fetched_on_a_later_try_is_copied_and_journalled_once() {
    let (ctx, project, heard) = unfetching("refetched-copy", &[LIMITED, LIMITED]);

    let copied = copying(&ctx).await;

    assert!(copied.is_ok(), "{copied:?}");
    assert!(cache(&project).join("kept").exists());
    assert_eq!(heard.said().len(), 2, "{:?}", heard.said());
    let journalled = journal(&ctx);
    let kept = journalled
        .iter()
        .filter(|change| matches!(change.kind, Kind::Copied { .. }));
    assert_eq!(kept.count(), 1, "{journalled:?}");
}

#[tokio::test(start_paused = true)]
async fn a_volume_whose_image_no_try_fetches_stops_the_start_in_the_engines_words() {
    let full = "failed to copy: write /var/lib/docker/tmp/GetImageBlob1: no space left on device";
    for (name, reason, tries, cause) in [
        ("limited-copy", LIMITED, 4, Some(PULL_THROTTLED)),
        ("full-copy", full, 1, None),
    ] {
        let (ctx, project, heard) = unfetching(name, &vec![reason; tries]);

        let refused = copying(&ctx).await.err();

        let said = refused.as_ref().and_then(|problem| problem.detail.clone());
        assert!(
            said.is_some_and(|said| said.contains(reason)),
            "{refused:?}"
        );
        assert_eq!(
            refused.map(|problem| (problem.code, problem.cause.map(|cause| cause.code))),
            Some((VOLUME_NOT_COPIED, cause))
        );
        assert_eq!(heard.said().len() + 1, tries, "{name}");
        assert!(!cache(&project).join("kept").exists(), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_volume_whose_image_may_not_be_fetched_stops_the_start_naming_the_setting() {
    let (mut ctx, project, heard) = unfetching("offline-copy", &[LIMITED]);
    ctx.settings.reaching = Reaching::without(REACH_REGISTRY_KEY);

    let refused = copying(&ctx).await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.code == VOLUME_NOT_COPIED
                && problem.cause.is_none()
                && problem
                    .remedies
                    .iter()
                    .any(|remedy| remedy.action.contains(REACH_REGISTRY_KEY))),
        "{refused:?}"
    );
    assert!(heard.said().is_empty(), "{:?}", heard.said());
    assert!(!cache(&project).join("kept").exists());
}

#[tokio::test]
async fn an_engine_that_cannot_say_what_it_keeps_stops_the_start_before_an_empty_mount_is_used() {
    let (mut ctx, project) = machine("unasked-copy");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    ctx.seams.engine_volumes = Volumed::silent() as Arc<_>;

    let refused = copying(&ctx).await.err();

    assert!(
        refused.is_some_and(|problem| problem.code.as_str().starts_with("DOCKER-")),
        "the engine's own refusal"
    );
    assert!(journal(&ctx).is_empty(), "nothing journalled");
}

#[cfg(unix)]
#[tokio::test]
async fn nothing_is_copied_through_a_link_standing_where_the_mount_goes() {
    let (mut ctx, project) = machine("linked-copy");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    let elsewhere = project.with_file_name("elsewhere");
    let _ = std::fs::create_dir_all(&elsewhere);
    let _ = std::fs::create_dir_all(project.join("mounts").join("jellyfin"));
    assert!(std::os::unix::fs::symlink(&elsewhere, cache(&project)).is_ok());
    let volumes = Volumed::holding(&[(VOLUME, &[("kept", "state")])]);
    ctx.seams.engine_volumes = volumes.clone() as Arc<_>;

    assert!(copying(&ctx).await.is_ok());

    assert!(volumes.handed_over().is_empty());
    assert!(std::fs::read_dir(&elsewhere).is_ok_and(|entries| entries.count() == 0));
}

#[tokio::test]
async fn a_copy_whose_journal_cannot_be_written_is_not_made() {
    let (mut ctx, project) = machine("unjournalled-copy");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    let volumes = Volumed::holding(&[(VOLUME, &[("kept", "state")])]);
    ctx.seams.engine_volumes = volumes.clone() as Arc<_>;
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(&journal);

    assert!(copying(&ctx).await.is_err());
    assert!(volumes.handed_over().is_empty(), "nothing copied");
}

#[tokio::test]
async fn a_copy_that_cannot_be_written_into_its_mount_stops_the_start_naming_it() {
    let (mut ctx, project) = machine("unwritten-copy");
    let _ = std::fs::remove_dir_all(project.join("config").join("jellyfin").join("cache"));
    ctx.seams.engine_volumes =
        Volumed::holding(&[(VOLUME, &[("kept", "state"), ("kept/deeper", "state")])]) as Arc<_>;

    let refused = copying(&ctx).await.err();

    assert!(
        refused.is_some_and(
            |problem| problem.code.as_str() == "STACK-12" && problem.summary.contains(VOLUME)
        ),
        "named and refused"
    );
}

#[tokio::test]
async fn the_volumes_of_the_proxy_are_copied_into_the_mounts_of_the_part_moved_in_its_place() {
    let (mut ctx, project) = machine("proxy-moved");
    crate::test_support::adapted::parts_recorded(&ctx);
    let volumes = Volumed::holding(&[
        (
            "lemonfiber_caddy_data",
            &[("caddy/certificates/kept", "issued")],
        ),
        ("lemonfiber_caddy_config", &[("caddy/autosave.json", "{}")]),
    ]);
    ctx.seams.engine_volumes = volumes.clone();

    let copied = copying(&ctx).await;

    assert!(copied.is_ok(), "{copied:?}");
    let mounted = project.join("mounts").join("caddy");
    for (from, file, held) in [
        ("data", "caddy/certificates/kept", "issued"),
        ("config", "caddy/autosave.json", "{}"),
    ] {
        assert_eq!(
            std::fs::read_to_string(mounted.join(from).join(file))
                .ok()
                .as_deref(),
            Some(held),
            "{from}"
        );
    }
    let handed = volumes.handed_over();
    assert_eq!(handed.len(), 2, "{handed:?}");
    assert!(
        handed
            .iter()
            .all(|(_, image)| image.starts_with("ghcr.io/lemonfiber/caddy@sha256:"))
    );
}

#[tokio::test]
async fn a_volume_of_the_proxy_its_moved_part_mounts_nowhere_is_not_copied() {
    let (mut ctx, project) = machine("proxy-unmounted");
    crate::test_support::adapted::parts_recorded(&ctx);
    let mut register = crate::app::plugins::read(&ctx).unwrap_or_default();
    let mut caddy = register
        .installed()
        .iter()
        .find(|one| one.plugin == "caddy")
        .cloned();
    for placed in caddy.iter_mut().flat_map(|one| &mut one.services) {
        placed.fields.mount.retain(|mount| mount.to != "/config");
    }
    register.forget("caddy");
    assert!(caddy.is_some_and(|caddy| register.record(caddy).is_ok()));
    assert!(
        crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register).is_ok()
    );
    let volumes = Volumed::holding(&[
        (
            "lemonfiber_caddy_data",
            &[("caddy/certificates/kept", "issued")],
        ),
        ("lemonfiber_caddy_config", &[("caddy/autosave.json", "{}")]),
    ]);
    ctx.seams.engine_volumes = volumes.clone();

    assert!(copying(&ctx).await.is_ok());

    let mounted = project.join("mounts").join("caddy");
    assert!(
        mounted
            .join("data")
            .join("caddy/certificates/kept")
            .exists()
    );
    assert!(!mounted.join("config").exists());
    assert_eq!(volumes.handed_over().len(), 1);
}
