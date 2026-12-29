//! The routes beside the reads and the actions, and what the stream says on its own.

use std::sync::Arc;

use lemonfiber_api::events::dashboard::Dashboard;
use lemonfiber_fixtures::passwords::a_password;
use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret, a_waking_key};
use serde_json::{json, Value};

use lemonfiber::cli::RawSetup;
use lemonfiber::setting_up::{by_flags, SetupFlags};
use lemonfiber_core::app::{dispatch, Command};
use lemonfiber_core::companion::Asked as Paired;
use lemonfiber_core::config::paths::{Paths, PUSH_ENDPOINTS, SECRETS};

use crate::companion;
use crate::surface::Surface;
use crate::world::{World, AT};
use crate::Seen;

/// Each route beside the reads and the actions, as it is asked, in order.
fn every_route() -> Vec<(&'static str, &'static str, Option<Value>)> {
    vec![
        ("GET", "/api/capabilities", None),
        (
            "POST",
            "/api/session",
            Some(json!({ "password": a_password() })),
        ),
        ("GET", "/api/setup", None),
        (
            "POST",
            "/api/keys",
            Some(
                json!({ "name": "home", "scope": "read", "purpose": "home-assistant", "password": a_password() }),
            ),
        ),
        (
            "POST",
            "/api/keys",
            Some(
                json!({ "name": "mcp", "scope": "read", "purpose": "mcp", "claim": true, "password": a_password() }),
            ),
        ),
        ("GET", "/api/keys", None),
        (
            "POST",
            "/api/push-endpoints",
            Some(json!({
                "name": "a-phone",
                "endpoint": "https://push.example/send/a-phone",
                "p256dh": a_phone_key(),
                "auth": a_phone_secret(),
            })),
        ),
        ("GET", "/api/push-endpoints", None),
        ("GET", "/api/push-endpoints/key", None),
        ("GET", "/api/device-keys", None),
        ("DELETE", "/api/session", None),
    ]
}

/// Every route beside the reads and the actions asked, what the stream says when the
/// dashboard is gathered, and what setup by flags concludes, kept.
pub(crate) async fn every(seen: &mut Seen) -> Option<()> {
    routes(seen).await?;
    set_up(seen).await
}

/// Every route beside the reads and the actions asked, and what the stream says when the
/// dashboard is gathered, kept.
async fn routes(seen: &mut Seen) -> Option<()> {
    let world = World::named("beside");
    companion::serving(&world);
    signing(&world);
    let mut surface = Surface::over(world).await?;
    let dashboard = Dashboard::against(Arc::new(surface.world().ctx.clone()));
    surface.live().refresh(&dashboard).await;
    for (method, path, body) in every_route() {
        seen.answered(surface.asked(method, path, body.as_ref()).await.envelopes);
    }
    woken(surface.world())?;
    let read = surface
        .asked("GET", &format!("/api/wakes/{WAKE}"), None)
        .await;
    seen.answered(read.envelopes);
    surface.live().refresh(&dashboard).await;
    let _ = tokio::fs::remove_dir_all(surface.world().root().join("data")).await;
    surface.live().refresh(&dashboard).await;
    seen.answered(surface.heard().await);
    seen.answered(surface.resumed("0-0").await);
    let replacing = Command::Companion(Paired::certificate(None));
    let replaced = dispatch(replacing, &surface.world().ctx).await;
    seen.dispatched(
        surface.world(),
        replaced.map(|outcome| outcome.envelope().to_json()),
    );
    Some(())
}

/// The world keeping the fixtures' own key pair to sign wakes with, so the public half it
/// answers is the same on every run.
fn signing(world: &World) {
    let kept = json!({ "schema": 1, "written_by": "0.0.0", "waking": a_waking_key() });
    let _ = std::fs::write(world.root().join(SECRETS), kept.to_string());
}

/// The id the wake the phone registered above was sent carried.
const WAKE: &str = "c2VudC10by1hLXBob25l";

/// A wake sent to the phone registered above, kept as delivering one keeps it.
fn woken(world: &World) -> Option<()> {
    let path = world.root().join(PUSH_ENDPOINTS);
    let mut kept: Value = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
    let phone = kept.get_mut("endpoints")?.get_mut(0)?.as_object_mut()?;
    phone.insert(
        "said".to_owned(),
        json!([{
            "id": WAKE,
            "title": "lemonfiber",
            "says": "Sonarr stopped answering",
            "at": AT,
        }]),
    );
    std::fs::write(&path, kept.to_string()).ok()
}

/// What setup by flags concludes, kept.
async fn set_up(seen: &mut Seen) -> Option<()> {
    let world = World::named("setup");
    let paths = Paths::at(world.root(), world.root());
    let given = RawSetup {
        yes: true,
        protocols: Some("torrent".to_owned()),
        data_location: Some(world.root().join("media")),
        library: Some("docker".to_owned()),
        household: Some(true),
        autostart: Some(false),
        watch: Some(true),
        ..RawSetup::default()
    };
    let flags = SetupFlags::parse(given).ok()?;
    let concluded = by_flags(&world.ctx, &paths, flags).await;
    seen.dispatched(&world, concluded.map(|report| report.to_json()));
    Some(())
}
