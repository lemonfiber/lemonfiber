use super::alone;
use crate::project::Reading;
use crate::test_support::{a_context, guard};

/// The guard as the bundle pins it is started with its settings, the rights its shape grants and
/// none of its secrets, and nothing is answered for a service nobody declares.
#[test]
fn a_guard_is_started_with_its_settings_and_rights_and_without_its_secrets() {
    let ctx = a_context().build();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let installed: Vec<_> = guard::moved().into_iter().collect();
    let setting = |name: &str| (name == "gluetun:provider").then(|| "mullvad".to_owned());
    let reading = Reading {
        setting: &setting,
        ..Reading::bare()
    };
    let started = manifest
        .as_ref()
        .and_then(|manifest| alone(manifest, &installed, guard::PLUGIN, &reading));

    let env = started.as_ref().map(|one| &one.env);
    assert_eq!(
        env.and_then(|env| env.get("VPN_SERVICE_PROVIDER"))
            .map(String::as_str),
        Some("mullvad")
    );
    assert!(env.is_some_and(|env| !env.contains_key("WIREGUARD_PRIVATE_KEY")));
    assert!(started.is_some_and(|one| {
        one.image.contains("@sha256:")
            && one.cap_add.iter().any(|given| given == "NET_ADMIN")
            && one.devices == ["/dev/net/tun:/dev/net/tun"]
            && one.keeps.first().is_some_and(|at| at == "/gluetun/auth")
    }));
    assert_eq!(
        manifest.and_then(|manifest| alone(&manifest, &installed, "nobody", &reading)),
        None
    );
}

/// A guard the stack itself declares is read as a plugin's is.
#[test]
fn a_guard_the_stack_declares_is_started_the_same_way() {
    let ctx = a_context().build();
    let started = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .and_then(|manifest| alone(&manifest, &[], guard::PLUGIN, &Reading::bare()));
    assert!(started.is_some_and(|one| one.cap_add.iter().any(|given| given == "NET_ADMIN")));
}
