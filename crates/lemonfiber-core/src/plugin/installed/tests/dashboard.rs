use super::super::super::register::{Register, Unreadable};
use super::{each, installed, placed, set, whole};
use crate::plugin::{Installed, Placed};

#[test]
fn a_service_shows_the_dashboard_line_and_icon_its_wiring_names_or_its_own() {
    let named = installed(|manifest| {
        for wiring in &mut manifest.wirings {
            wiring.dashboard_description = Some("Comics".to_owned());
            wiring.dashboard_icon = Some("kavita.png".to_owned());
        }
    });
    let one = placed(named.as_ref(), "komga");
    assert_eq!(
        one.as_ref().map(|one| one.description.as_str()),
        Some("Comics")
    );
    assert_eq!(
        one.as_ref().map(Placed::icon).as_deref(),
        Some("kavita.png")
    );

    let own = placed(whole().as_ref(), "komga");
    assert_eq!(
        own.as_ref().map(|one| one.description.as_str()),
        Some("Reads your comics on any browser")
    );
    assert_eq!(own.as_ref().map(Placed::icon).as_deref(), Some("komga.png"));
}

#[test]
fn only_a_health_asked_over_http_keeps_its_path() {
    let health = |kind, path: Option<&str>| {
        installed(|manifest| {
            set(manifest, |service| {
                service.health = Some(lemonfiber_plugin::Health {
                    kind,
                    path: path.map(str::to_owned),
                    run: None,
                    timeout_s: None,
                });
            });
        })
    };
    let kept =
        |record: Option<Installed>| placed(record.as_ref(), "komga").and_then(|one| one.health);

    assert_eq!(
        kept(health(lemonfiber_plugin::HealthKind::Http, Some("/ping"))),
        Some("/ping".to_owned())
    );
    assert_eq!(
        kept(health(lemonfiber_plugin::HealthKind::Tcp, Some("/ping"))),
        None
    );
}

#[test]
fn a_record_carrying_a_dashboard_value_this_build_would_not_have_written_is_refused() {
    let read = reread(|placed| placed.health = Some("@elsewhere/health".to_owned()));

    assert!(
        matches!(&read, Err(Unreadable::Damaged(why)) if why.contains("would not have written")),
        "{read:?}"
    );
}

#[test]
fn a_recorded_icon_that_is_no_pictures_name_reads_as_none_named() {
    for icon in ["mdi-magnet", "komga.svg", "https://example.com/komga.png"] {
        let read = reread(|placed| placed.icon = Some(icon.to_owned())).ok();
        let one = placed(read.as_ref().and_then(|read| read.holds("komga")), "komga");
        assert_eq!(
            one.as_ref().map(|one| one.icon.clone()),
            Some(None),
            "{icon}"
        );
        assert_eq!(
            one.as_ref().map(Placed::icon).as_deref(),
            Some("komga.png"),
            "{icon}"
        );
    }
    let kept = reread(|placed| placed.icon = Some("kavita.png".to_owned())).ok();
    assert_eq!(
        placed(kept.as_ref().and_then(|read| read.holds("komga")), "komga")
            .and_then(|one| one.icon),
        Some("kavita.png".to_owned())
    );
}

/// The register read back where every service of the plugin it holds was changed by `alter`.
fn reread(alter: impl Fn(&mut Placed)) -> Result<Register, Unreadable> {
    let Some(mut one) = whole() else {
        unreachable!("the fixture reads");
    };
    each(&mut one, alter);
    let mut register = Register::empty();
    assert_eq!(register.record(one), Ok(()));
    Register::parse(&register.to_json().unwrap_or_default())
}
