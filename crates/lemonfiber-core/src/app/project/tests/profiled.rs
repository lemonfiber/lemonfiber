//! The files written beside the project, and what the overlay merged after it comes to.

use super::{machine, manifest, plan};
use crate::instant::Instant;
use crate::stack::compose::Action;

/// A project holding a stack service of the `dl` profile and a plugin's service.
const HOLDING: &str =
    "services:\n  sonarr:\n    profiles:\n    - dl\n  komga:\n    profiles:\n    - plugin-komga\n";

/// `ctx` with komga recorded as installed, naming no form, so it joins every one.
fn komga_installed(ctx: &crate::app::Ctx) {
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(crate::test_support::an_installed("komga", Vec::new()));
    if let Some(kept) = crate::app::plugins::kept_at(ctx) {
        let _ = std::fs::write(kept, register.to_json().unwrap_or_default());
    }
}

/// What the profiles file holds.
fn beside(project: &std::path::Path) -> String {
    std::fs::read_to_string(project.join(".env")).unwrap_or_default()
}

#[test]
fn a_start_names_its_profiles_and_a_later_write_keeps_them_beside_every_plugins() {
    let (ctx, project) = machine("profiled");
    komga_installed(&ctx);
    assert!(super::super::kept(&ctx, HOLDING).is_ok());
    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=plugin-komga\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );

    let started = super::super::materialised_with(
        &ctx,
        &super::super::held(&ctx).unwrap_or_default(),
        super::super::Pass::Write,
        Some(
            &["media".to_owned(), "plugin-komga".to_owned()]
                .into_iter()
                .collect(),
        ),
    );
    assert!(started.is_ok(), "{started:?}");
    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=media,plugin-komga\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );

    let without = "services:\n  sonarr:\n    profiles:\n    - dl\n";
    assert!(super::super::kept(&ctx, without).is_ok());
    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=media\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );
}

/// A project holding a service of a plugin the bundle installs, written into the stack's
/// `media` profile, beside another plugin's service.
const MOVED: &str = "services:\n  jellyfin-adapter:\n    profiles:\n    - media\n  komga:\n    profiles:\n    - plugin-komga\n";

/// A plugin the bundle installs sits in a stack profile, so plain Compose starts it with
/// that profile as it does the stack's own services, and not as every plugin's is.
#[test]
fn a_service_in_a_stack_profile_is_started_with_that_profile_alone() {
    let (ctx, project) = machine("profiled-moved");
    komga_installed(&ctx);
    assert!(super::super::kept(&ctx, MOVED).is_ok());
    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=plugin-komga\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );

    let started = super::super::materialised_with(
        &ctx,
        &super::super::held(&ctx).unwrap_or_default(),
        super::super::Pass::Write,
        Some(
            &["media".to_owned(), "plugin-komga".to_owned()]
                .into_iter()
                .collect(),
        ),
    );
    assert!(started.is_ok(), "{started:?}");
    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=media,plugin-komga\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );
}

#[test]
fn a_plugin_record_that_cannot_be_read_leaves_the_stacks_profiles_alone() {
    let (ctx, project) = machine("profiled-unreadable");
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::write(kept, "not a record");
    }

    assert!(super::super::kept(&ctx, HOLDING).is_ok());

    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );
}

#[test]
fn a_profiles_file_somebody_edited_is_kept() {
    let (ctx, project) = machine("profiled-edited");
    assert!(super::super::kept(&ctx, HOLDING).is_ok());
    assert!(std::fs::write(project.join(".env"), "COMPOSE_PROFILES=mine\n").is_ok());

    let started = super::super::materialised_with(
        &ctx,
        &super::super::held(&ctx).unwrap_or_default(),
        super::super::Pass::Write,
        Some(&["media".to_owned()].into_iter().collect()),
    );

    assert!(started.is_ok(), "{started:?}");
    assert_eq!(beside(&project), "COMPOSE_PROFILES=mine\n");
}

#[test]
fn the_operators_overlay_is_read_after_the_project() {
    let (mut ctx, project) = machine("profiled-overlay");
    komga_installed(&ctx);
    let overlay = crate::overlay::at(&ctx.settings.env_file.clone().unwrap_or_default());
    assert!(std::fs::write(&overlay, "services: {}\n").is_ok());
    ctx.settings.overlays = vec![overlay.clone()];

    assert!(super::super::kept(&ctx, HOLDING).is_ok());

    assert_eq!(
        beside(&project),
        format!(
            "COMPOSE_PROFILES=plugin-komga\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml:{}\n",
            overlay.display()
        )
    );
}

#[test]
fn an_overlay_mounting_the_data_location_again_is_read_with_the_project() {
    let (mut ctx, _) = machine("crowded-overlay");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(crate::config::store::set(&env, "DATA_ROOT", "/srv/media").is_ok());
    let overlay = crate::overlay::at(&env);
    assert!(std::fs::write(
        &overlay,
        "services:\n  sonarr:\n    volumes:\n    - ${DATA_ROOT}/downloads:/downloads\n"
    )
    .is_ok());
    ctx.settings.overlays = vec![overlay];
    let project = "services:\n  sonarr:\n    volumes:\n    - /srv/media:/data\n";
    assert!(super::super::kept(&ctx, project).is_ok());

    let crowded = super::super::crowded(&ctx);

    assert_eq!(
        crowded
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        ["sonarr"]
    );
}

#[test]
fn an_overlay_whose_path_cannot_be_listed_leaves_plain_compose_reading_the_project() {
    let (mut ctx, project) = machine("profiled-colon");
    komga_installed(&ctx);
    let overlay = project.with_file_name("over:lay.yml");
    assert!(std::fs::write(&overlay, "services: {}\n").is_ok());
    ctx.settings.overlays = vec![overlay];

    assert!(super::super::kept(&ctx, HOLDING).is_ok());

    assert_eq!(
        beside(&project),
        "COMPOSE_PROFILES=plugin-komga\nCOMPOSE_FILE=compose.generated.yml:compose.labels.yml\n"
    );
}

#[test]
fn labels_that_cannot_be_written_beside_the_project_refuse_the_write() {
    let (ctx, project) = machine("profiled-unlabelled");
    assert!(std::fs::create_dir_all(project.join(crate::project::LABELS)).is_ok());

    assert!(super::super::kept(&ctx, HOLDING).is_err());
}

#[test]
fn a_project_declared_unmanaged_is_neither_written_nor_profiled_beside() {
    let (mut ctx, project) = machine("profiled-unmanaged");
    ctx.settings.unmanaged = vec![
        (crate::project::FILE.to_owned(), "mine".to_owned()),
        (super::super::profiled::FILE.to_owned(), "mine".to_owned()),
    ];

    let written = super::super::materialised(&ctx, HOLDING, super::super::Pass::Write);

    assert!(written.is_ok_and(|edit| edit.is_none()));
    assert!(!project.join(crate::project::FILE).exists());
    assert!(!project.join(".env").exists());
}

#[cfg(unix)]
#[test]
fn a_project_reached_through_a_link_is_not_written_through() {
    let (ctx, project) = machine("profiled-linked");
    let elsewhere = project.with_file_name("elsewhere.yml");
    assert!(std::fs::write(&elsewhere, "theirs").is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, project.join(crate::project::FILE)).is_ok());

    let written = super::super::materialised(&ctx, HOLDING, super::super::Pass::Write);

    assert!(written.is_err());
    assert_eq!(
        std::fs::read_to_string(&elsewhere).ok().as_deref(),
        Some("theirs")
    );
}

#[test]
fn rewriting_a_project_that_would_not_change_journals_nothing() {
    let (ctx, _) = machine("profiled-unchanged");
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the carried stack reads")
    };

    let first = super::super::rewritten(
        &ctx,
        &manifest,
        &[],
        "plugin komga",
        Instant::from_seconds(1),
    );
    let second = super::super::rewritten(
        &ctx,
        &manifest,
        &[],
        "plugin komga",
        Instant::from_seconds(2),
    );

    assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
    assert_eq!(super::journal(&ctx).len(), 1);
}

/// Prepare the project for `action` over a plan of `profiles`.
async fn prepared(ctx: &crate::app::Ctx, profiles: &[&str], action: &Action) -> bool {
    let Some(manifest) = manifest() else {
        return false;
    };
    let plan = crate::stack::closure::Plan {
        profiles: profiles.iter().map(|one| (*one).to_owned()).collect(),
        ..plan()
    };
    super::super::prepared(ctx, &manifest, &plan, action)
        .await
        .is_ok()
}

#[tokio::test]
async fn only_a_start_of_whole_forms_writes_which_forms_run() {
    let (ctx, project) = machine("profiled-single");
    assert!(prepared(&ctx, &["tv"], &Action::Up).await);
    let started = beside(&project);
    assert!(started.starts_with("COMPOSE_PROFILES=tv\n"), "{started}");

    let sonarr = || vec!["sonarr".to_owned()];
    for action in [
        Action::Start(sonarr()),
        Action::Restart(sonarr()),
        Action::Stop(sonarr()),
        Action::Once("sonarr".to_owned()),
    ] {
        assert!(prepared(&ctx, &["media", "tv"], &action).await);
        assert_eq!(beside(&project), started, "{action:?}");
    }

    assert!(prepared(&ctx, &["media", "tv"], &Action::Up).await);
    assert!(beside(&project).starts_with("COMPOSE_PROFILES=media,tv\n"));
}

#[test]
fn the_profile_of_a_service_another_runs_inside_is_kept_with_it() {
    let (ctx, project) = machine("profiled-inside");
    let mut inside = crate::test_support::a_placed("client", &[], None);
    inside.fields.network = Some(lemonfiber_manifest::container::Network {
        via: Some("network.egress-guard".into()),
        fenced: false,
        internal: false,
        egress_for: None,
        fronted: false,
    });
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(crate::test_support::an_installed("client", vec![inside]));
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::write(kept, register.to_json().unwrap_or_default());
    }
    let guard = manifest()
        .and_then(|manifest| {
            manifest
                .services
                .into_iter()
                .find(|service| service.id == "gluetun")
        })
        .map(|service| service.profile)
        .unwrap_or_default();
    let text = "services:\n  client:\n    profiles:\n    - plugin-client\n";

    assert!(super::super::kept(&ctx, text).is_ok());

    let written = beside(&project);
    assert!(!guard.is_empty());
    assert!(
        written.contains(&guard) && written.contains("plugin-client"),
        "{written}"
    );
}
