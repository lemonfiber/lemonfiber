use super::behind_a_fence;
use crate::test_support::letting::{listened, PORT};

/// A machine keeping its certificate and its settings in one directory, the operator having
/// written an address of their own for the stack's services.
fn machine(name: &str) -> crate::app::Ctx {
    let dir = lemonfiber_fixtures::scratch::Scratch::new(&format!("behind-a-fence-{name}"));
    let path = dir.to_path_buf();
    let mut ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            companion: Some(path.clone()),
            ..crate::config::Settings::default()
        })
        .holding(dir)
        .build();
    ctx.settings.env_file = Some(path.join(".env"));
    ctx.settings.events_address = Some("https://core.home:8443".to_owned());
    ctx
}

#[test]
fn a_service_behind_a_fence_is_told_the_address_its_fence_opens_whatever_the_operator_wrote() {
    let ctx = machine("told");
    listened(&ctx, PORT);

    let told = behind_a_fence(&ctx);

    assert_eq!(
        told.map(|told| told.base),
        Ok(format!("https://host.docker.internal:{PORT}"))
    );
}

#[test]
fn a_service_behind_a_fence_is_told_nothing_where_the_core_has_listened_nowhere() {
    assert!(behind_a_fence(&machine("silent")).is_err());
}
