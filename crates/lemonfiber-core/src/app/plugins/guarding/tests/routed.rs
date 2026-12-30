//! A request gate that holds routes when it moves onto its plugin, handed the ones it should
//! hold by the act that moved it.

use super::*;
use crate::app::targets::MediaServer;
use crate::ports::service::{Gated, Target};
use crate::test_support::media;

/// The key filed under the gate's name in the media server, which the gate presents there.
const KEPT: &str = "kept";

/// The internal encrypted port the media server declares.
const INTERNAL_TLS: u16 = 8920;

/// A major of the media server's API that the bundle's does not answer in.
const LEFT_BEHIND: u32 = 1;

/// The route to the media server under [`KEPT`], forwarding to `majors`.
fn to_the_media_server(majors: Vec<u32>) -> Gated {
    Gated {
        target: Target::MediaServer { pins: Vec::new() },
        path: media::PLUGIN.to_owned(),
        address: format!("https://{}:{INTERNAL_TLS}", media::PLUGIN),
        majors,
        credential: KEPT.to_owned(),
        tokens: Vec::new(),
    }
}

/// The majors the media server of `ctx` answers in, as what is installed says it.
fn answered_in(ctx: &Ctx) -> Vec<u32> {
    crate::seed::run::managed(ctx)
        .and_then(|(_, _, fillers)| MediaServer::of(&fillers))
        .and_then(|server| server.gated().map(|pairing| pairing.majors.clone()))
        .unwrap_or_default()
}

/// **The act that moves the gate hands it its routes**: the one it held to a major the media
/// server no longer answers in forwards to the one it does, under the key it held.
#[tokio::test]
async fn a_gate_moved_with_a_route_to_an_earlier_major_is_handed_the_one_that_runs() {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.ports.internal_tls = Some(INTERNAL_TLS);
    let held = Arc::new(guards::Gate::admitting(vec![to_the_media_server(vec![
        LEFT_BEHIND,
    ])]));
    let http = holding(
        &held,
        vec![
            (media::serve("declared"), media::answered(&declared)),
            (media::serve("filed_as"), media::answered(&[KEPT])),
        ],
        (true, ""),
    );
    let mut ctx = media::MOVED.keyed(unmoved("guards-moved-with-routes").with_http(http));
    ctx.seams.engine = Arc::new(running(&[GATE, DECLINE]).alongside(media::running()));

    let moved = super::super::taken_alone(&ctx, &manifest(&ctx)).await;

    assert_eq!(moved, both_moved());
    let majors = answered_in(&ctx);
    assert!(
        !majors.is_empty() && !majors.contains(&LEFT_BEHIND),
        "{majors:?}"
    );
    assert_eq!(held.routes(), vec![to_the_media_server(majors)]);
}
