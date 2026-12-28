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
