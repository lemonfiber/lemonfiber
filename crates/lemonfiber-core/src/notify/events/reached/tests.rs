//! Where a service is told to send what happened, and the certificate it pins there.

use super::{Told, HOST, PATH};
use crate::app::Ctx;
use crate::companion::served::{record, Served};
use crate::config::Settings;
use crate::platform::Environment;

/// The port served on in these cases.
const PORT: u16 = 8471;

/// A machine on `environment`, keeping its configuration under a directory of its own,
/// with the operator's address where `written` names one.
fn machine(named: &str, environment: Environment, written: Option<&str>) -> Ctx {
    let dir = lemonfiber_fixtures::scratch::Scratch::new(&format!("events-reached-{named}"));
    crate::test_support::a_context()
        .environment(environment)
        .settings(Settings {
            companion: Some(dir.to_path_buf()),
            env_file: Some(dir.join(".env")),
            events_address: written.map(str::to_owned),
            ..Settings::default()
        })
        .holding(dir)
        .build()
}

/// Where a service on `ctx`'s machine tells the core what happened.
fn address(ctx: &Ctx) -> Result<Told, String> {
    super::served(ctx).map(super::Served::told)
}

/// The digest of the certificate `ctx` keeps.
fn pinned(ctx: &Ctx) -> String {
    ctx.settings
        .companion
        .as_deref()
        .and_then(|dir| crate::certificate::kept(ctx.seams.confined.as_ref(), dir).ok())
        .flatten()
        .map(|kept| kept.fingerprint)
        .unwrap_or_default()
}

#[test]
fn a_service_is_told_the_listeners_port_by_its_host_name_and_pins_its_certificate() {
    for environment in [Environment::LinuxNative, Environment::MacOs] {
        let ctx = machine("listener", environment, None);
        crate::listener::tests::serving_on(&ctx, PORT);

        let told = address(&ctx);

        assert_eq!(
            told,
            Ok(Told {
                address: format!("https://{HOST}:{PORT}{PATH}"),
                pin: pinned(&ctx),
            })
        );
        assert_eq!(told.map(|told| told.pin.len()), Ok(64));
    }
}

/// However the web surface was served, no service is told its port.
#[test]
fn a_service_is_never_told_the_web_surfaces_own_port() {
    let ctx = machine("web-surface", Environment::MacOs, None);
    if let Some(dir) = ctx.settings.companion.as_deref() {
        assert!(record(
            dir,
            Served {
                port: PORT,
                encrypted: true,
                network: true,
            },
        )
        .is_ok());
    }

    assert!(address(&ctx).is_err_and(|why| why.contains("lemonfiber hosting install metrics")));
}

#[test]
fn the_address_the_operator_wrote_takes_the_place_of_the_host_name_with_the_same_pin() {
    let ctx = machine(
        "written",
        Environment::LinuxNative,
        Some("https://192.168.1.20:8471/"),
    );

    let told = address(&ctx);

    assert_eq!(
        told,
        Ok(Told {
            address: format!("https://192.168.1.20:8471{PATH}"),
            pin: pinned(&ctx),
        })
    );
}

#[test]
fn an_address_that_is_not_the_web_interfaces_https_one_is_refused_naming_the_setting() {
    for written in [
        "http://192.168.1.20:8471",
        "https://192.168.1.20:8471/api",
        "https://user@192.168.1.20:8471",
        "https://192.168.1.20:8471/?to=elsewhere",
        "not an address",
    ] {
        let ctx = machine("refused", Environment::LinuxNative, Some(written));
        assert!(
            address(&ctx).is_err_and(|why| why.contains("LEMONFIBER_EVENTS_ADDRESS")),
            "{written}"
        );
    }
}

#[test]
fn with_nowhere_to_keep_a_certificate_no_service_is_told_anywhere() {
    let ctx = crate::test_support::a_context().build();

    assert!(address(&ctx).is_err_and(|why| why.contains("configuration directory")));
}

#[test]
fn a_certificate_kept_without_its_key_tells_no_service_and_says_why() {
    let ctx = machine(
        "half-kept",
        Environment::LinuxNative,
        Some("https://192.168.1.20:8471"),
    );
    if let Some(dir) = ctx.settings.companion.as_deref() {
        let _ = std::fs::write(dir.join(crate::certificate::own().certificate), "half");
    }

    assert!(address(&ctx).is_err_and(|why| why.contains("certificate the web interface")));
}
