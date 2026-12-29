//! A world running cross-seeding and announce-driven grabbing beside its stack: each a
//! plugin of one adapter speaking its contract, answered by the fixture upstream through
//! the contract's own dispatcher.

use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_contract::capabilities::torrent::crossseed;
use lemonfiber_contract::wire;
use lemonfiber_core::ports::http::{Request, Response};
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::upstream::Upstream;
use lemonfiber_testing::adapted::{self, Adapted};
use serde_json::json;

use crate::world::{World, DIGEST};

/// The cross-seed tool's plugin and its adapter.
const CROSS_SEED: Adapted = Adapted {
    plugin: "cross-seed",
    adapter: "cross-seed-adapter",
    port: 18_101,
};

/// The announce watcher's plugin and its adapter.
const AUTOBRR: Adapted = Adapted {
    plugin: "autobrr",
    adapter: "autobrr-adapter",
    port: 18_102,
};

/// Both automations, each by its adapter and the capability it fills.
const AUTOMATIONS: [(Adapted, &str); 2] = [
    (CROSS_SEED, crossseed::CAPABILITY),
    (AUTOBRR, announce::CAPABILITY),
];

/// `world` with both automations running beside its stack.
pub(crate) fn running(world: World) -> World {
    let world = world.beside(
        &AUTOMATIONS.map(|(adapted, _)| adapted),
        Fake::handing(|request| Box::pin(async move { Ok(answered(&request).await) })),
    );
    world.recording(
        &json!({ "installed": AUTOMATIONS.map(|(adapted, capability)| json!({
        "plugin": adapted.plugin,
        "version": "1.0.0",
        "services": [{
            "service": adapted.adapter,
            "image": format!("example.invalid/{}", adapted.adapter),
            "digest": DIGEST,
            "tag": "1.0.0",
            "config_path": "/config",
            "takes_data": false,
            "provides": [capability],
            "speaks": [format!("{capability}@1")],
            "listens": adapted::PORT,
            "contract": adapted::PORT,
        }],
    })) }),
    );
    world
}

/// What the fixture upstream answers `request`, through the dispatcher of the
/// capability it asks.
async fn answered(request: &Request) -> Response {
    let upstream = Upstream::default();
    let body = request.body.as_deref().unwrap_or_default().as_bytes();
    let seeding = adapted::operation(request, crossseed::CAPABILITY, crossseed::MAJOR);
    let announcing = adapted::operation(request, announce::CAPABILITY, announce::MAJOR);
    adapted::responded(match (seeding, announcing) {
        (Some(operation), _) => crossseed::dispatch(&upstream, operation, body).await,
        (None, Some(operation)) => announce::dispatch(&upstream, operation, body).await,
        (None, None) => Err(wire::Refusal::unknown_operation(&request.url)),
    })
}
