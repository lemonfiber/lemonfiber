//! A renderer that reaches the core from behind its fence, whether the operator lets it, and a
//! machine the core has listened on for it.

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_manifest::container::{Network, Posture};

use crate::app::Ctx;
use crate::instant::Instant;
use crate::plugin::{Grant, Installed};

/// The plugin, and the renderer it brings.
pub(crate) const RENDERER: &str = "charts";

/// The adapter in front of it.
pub(crate) const RENDERER_ADAPTER: &str = "charts-adapter";

/// The address the engine of these cases gives this machine.
const GATEWAY: &str = "172.17.0.1";

/// The port the core has listened on.
pub(crate) const PORT: u16 = 20_123;

/// What a fence opened to the core is handed on a machine [`listened`] on.
pub(crate) fn opening() -> String {
    format!("{GATEWAY}:{PORT}")
}

/// A renderer held inside the stack, with a confined adapter in front of it publishing its
/// contract port: each behind a fence of its own, and granted nothing.
pub(crate) fn a_renderer() -> Installed {
    let mut upstream = super::a_placed(RENDERER, &[], Some(3000));
    upstream.fields.network = Some(Network {
        internal: true,
        ..Network::default()
    });
    let mut adapter = super::a_placed(RENDERER_ADAPTER, &[render::CAPABILITY], None);
    adapter.listens = Some(8080);
    adapter.fields.posture = Posture::Confined;
    adapter.speaks = vec![lemonfiber_contract::spoken(
        render::CAPABILITY,
        render::MAJOR,
    )];
    adapter.fronts = Some(RENDERER.to_owned());
    super::an_installed(RENDERER, vec![upstream, adapter])
}

/// The grant letting `service` of [`a_renderer`] reach the core, approved at `at` where it was.
pub(crate) fn letting(service: &str, at: Option<u64>) -> Grant {
    Grant {
        at: at.map(Instant::from_seconds),
        ..Grant::of_the_core(service, render::CAPABILITY)
    }
}

/// [`a_renderer`], each of its services let reach the core.
pub(crate) fn a_renderer_let_through() -> Installed {
    Installed {
        granted: vec![
            letting(RENDERER, Some(1)),
            letting(RENDERER_ADAPTER, Some(1)),
        ],
        ..a_renderer()
    }
}

/// Keep that a run has served the core's listener on `port` of `ctx`'s machine.
pub(crate) fn listened(ctx: &Ctx, port: u16) {
    let at = if ctx.environment.resolves_host_gateway() {
        "127.0.0.1"
    } else {
        GATEWAY
    };
    let kept = serde_json::json!({
        "schema": 1,
        "written_by": "0.0.1",
        "wanted": true,
        "port": port,
        "gateway": GATEWAY,
        "served": format!("{at}:{port}"),
    });
    if let Some(path) = crate::app::targets::beside_env(ctx, crate::config::paths::STACK_LISTENER) {
        let _ = std::fs::write(path, kept.to_string());
    }
}

/// Record `installed` alone as what is installed on `ctx`'s machine.
pub(crate) fn recorded(ctx: &Ctx, installed: Installed) {
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(installed);
    if let Some(kept) = crate::app::plugins::kept_at(ctx) {
        let _ = std::fs::write(kept, register.to_json().unwrap_or_default());
    }
}
