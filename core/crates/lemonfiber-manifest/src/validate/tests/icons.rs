//! The icon a stack service's dashboard entry names.

use super::{today, validate, Manifest, SHIPPED};

#[test]
fn a_dashboard_icon_that_is_no_pictures_name_is_refused_naming_the_field() {
    let refused = |icon: &str| {
        let Ok(mut manifest) = Manifest::from_toml(SHIPPED) else {
            unreachable!("the shipped stack reads");
        };
        let mut named = String::new();
        if let Some(service) = manifest.services.first_mut() {
            named = format!("service {}.dashboard.icon", service.id);
            service.dashboard.icon = Some(icon.to_owned());
        }
        validate(&manifest, today())
            .iter()
            .any(|one| one.location == named && one.message.contains("never an address"))
    };
    for good in ["sonarr.png", "generic.png"] {
        assert!(!refused(good), "{good}");
    }
    for bad in [
        "https://example.com/a.png",
        "",
        "{{X}}.png",
        "mdi-magnet",
        "sonarr.svg",
    ] {
        assert!(refused(bad), "{bad:?}");
    }
}
