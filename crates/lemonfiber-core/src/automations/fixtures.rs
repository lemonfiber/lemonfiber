//! A machine running the carried stack beside an automation installed as a plugin, for the
//! tests of cross-seeding and announce-driven grabbing.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use crate::app::targets::project_directory;
use crate::app::Ctx;
use crate::config::Settings;
use crate::test_support::{contracted_engine, CONTRACTED_KEY};

/// Where the adapter of any plugin says whether its upstream answers.
pub(super) const READY: &str = "/lemonfiber/adapter/v1/ready";

/// The answer of an adapter whose upstream answers.
pub(super) fn ready() -> (&'static str, Answer) {
    (READY, Answer::reply(200, "true"))
}

/// What an adapter whose upstream is down answers.
pub(super) fn down() -> Answer {
    Answer::served(
        503,
        "application/problem+json",
        r#"{"type":"unavailable","detail":"its upstream is down"}"#,
    )
}

/// An answer carrying `value` as the operation's result.
pub(super) fn answered(value: &serde_json::Value) -> Answer {
    Answer::reply(200, value.to_string())
}

/// A context with nothing installed, its settings beside an env file in `project`,
/// reaching `http`, its engine running `service` with `mounts`.
pub(super) fn bare(
    project: &std::path::Path,
    service: &str,
    mounts: &[(&str, &str)],
    http: Arc<Fake>,
) -> Ctx {
    let env = project.join(".env");
    let _ = std::fs::write(&env, "");
    crate::test_support::a_context()
        .engine(Arc::new(contracted_engine(&[service]).mounting(mounts)))
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .build()
        .with_http(http)
}

/// `capability`'s first major at the newest minor this build publishes, as a service declares it.
fn newest(capability: &str) -> String {
    let minor = lemonfiber_contract::capabilities::all()
        .iter()
        .find(|one| one.name == capability && one.major == 1)
        .map_or(0, lemonfiber_contract::Capability::highest_minor);
    format!("{capability}@1.{minor}")
}

/// The same, with `service` installed as a plugin of its own name, keyed and chosen to fill
/// `capability`, declaring its newest minor.
pub(super) fn installed(
    project: &std::path::Path,
    service: &str,
    capability: &str,
    mounts: &[(&str, &str)],
    http: Arc<Fake>,
) -> Ctx {
    declaring(
        project,
        service,
        (capability, &newest(capability)),
        mounts,
        http,
    )
}

/// The same, its plugin declaring the contract of the capability it fills as the second of
/// `fills` says.
pub(super) fn declaring(
    project: &std::path::Path,
    service: &str,
    fills: (&str, &str),
    mounts: &[(&str, &str)],
    http: Arc<Fake>,
) -> Ctx {
    let (capability, speaks) = fills;
    let ctx = bare(project, service, mounts, http);
    let stack =
        project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref()).unwrap_or_default();
    let key = crate::plugin::key_file(&stack, service);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&stack));
    let _ = std::fs::write(&key, CONTRACTED_KEY);
    let _ = crate::config::store::set(
        ctx.settings.env_file.as_deref().unwrap_or(project),
        crate::wiring::FILLS_KEY,
        &format!("{capability}={service}"),
    );
    let kept_at = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    let mut register = crate::plugin::Register::empty();
    let mut plugin = crate::test_support::contracted(service, service, capability);
    for placed in &mut plugin.services {
        placed.speaks = vec![speaks.to_owned()];
    }
    let _ = register.record(plugin);
    let _ = crate::app::record::keep(kept_at.as_deref(), &register);
    ctx
}

/// The same machine with `service`'s key gone, so it cannot be asked over its contracts.
pub(super) fn unkeyed(ctx: &Ctx, service: &str) {
    let stack =
        project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref()).unwrap_or_default();
    let _ = std::fs::remove_file(crate::plugin::key_file(&stack, service));
}

/// The same machine with its plugin register unreadable, so its stack cannot be read.
pub(super) fn unregistered(ctx: &Ctx) {
    if let Some(at) = crate::app::targets::beside_env(ctx, crate::config::paths::PLUGINS) {
        let _ = std::fs::write(at, "not a register");
    }
}
