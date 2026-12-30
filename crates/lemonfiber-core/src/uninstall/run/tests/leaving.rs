//! What a run goes by once it removed its own settings.

use super::*;

/// The settings a run removed itself are not ones that went missing under it.
#[tokio::test]
async fn a_run_that_removed_its_settings_goes_on_as_one_nobody_set_up() {
    let held = lemonfiber_fixtures::scratch::Scratch::named("uninstall-unset");
    let paths = crate::config::paths::Paths::rooted(&held.join("config"), &held.join("data"));
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    assert!(std::fs::write(paths.env_file(), "").is_ok());
    let ctx = crate::test_support::a_context()
        .build()
        .surrounded_by(crate::config::Surroundings {
            paths: Some(paths.clone()),
            ..crate::config::Surroundings::default()
        });
    assert!(std::fs::remove_dir_all(paths.config_dir()).is_ok());
    assert!(ctx.as_it_stands(false).await.is_err());

    assert!(confirmed(&ctx, Tier::Stop).await.is_some());

    assert!(ctx.as_it_stands(false).await.is_ok());
}

/// Jobs that cannot be read are no reason to stay: the list says it is short, and the removal
/// goes on and names them with how to see which there are.
#[tokio::test]
async fn jobs_that_cannot_be_read_are_said_before_and_after_and_hold_nothing_up() {
    let manager =
        lemonfiber_fixtures::hosting::Hosting::with(crate::ports::hosting::Manager::Systemd);
    manager.hide("it is locked");
    let ctx = a_machine().with_hosting(manager as Arc<dyn crate::ports::Host>);

    let manifest = read(&ctx, Tier::Configuration).await;
    assert!(manifest.is_some_and(|manifest| manifest
        .confidence
        .unread
        .iter()
        .any(|why| why.contains("it is locked"))));

    let removal = confirmed(&ctx, Tier::Configuration).await;
    let left = removal.as_ref().map(left).unwrap_or_default();
    assert!(
        left.iter()
            .any(|one| one.by_hand == "lemonfiber hosting" && one.why.contains("it is locked")),
        "{removal:?}"
    );
}

/// A job this installation put on the machine comes off it once its settings go.
#[tokio::test]
async fn a_job_of_this_installation_comes_off_with_its_settings() {
    let manager =
        lemonfiber_fixtures::hosting::Hosting::with(crate::ports::hosting::Manager::Systemd);
    let mut held = lemonfiber_fixtures::hosting::Hosting::installed(
        "upkeep",
        crate::ports::hosting::Standing::Running,
    );
    held.output = Some(layout().hosted().join("upkeep.log"));
    manager.hold("upkeep", held);
    let ctx = a_machine().with_hosting(manager.clone() as Arc<dyn crate::ports::Host>);

    let removal = confirmed(&ctx, Tier::Configuration).await;

    assert!(removal.is_some());
    assert_eq!(manager.withdrawn(), ["upkeep"]);
}

/// Who holds each part is forgotten with the settings, so a file that stays behind speaks for no
/// part of the next install.
#[tokio::test]
async fn a_removal_of_the_settings_forgets_who_holds_each_part() {
    let ctx = a_machine();
    let field = crate::seed::run::owning::FIELD;
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record("seerr", field, "ours", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);
    let recorded = || {
        let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
        baseline.expected("seerr", field).map(str::to_owned)
    };
    assert_eq!(recorded().as_deref(), Some("ours"));

    assert!(confirmed(&ctx, Tier::Configuration).await.is_some());

    assert_eq!(recorded(), None);
}
