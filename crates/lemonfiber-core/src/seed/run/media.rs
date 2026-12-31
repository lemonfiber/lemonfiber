//! The media server and everything that signs in to it as its administrator, in the order a
//! fresh stack needs them.

use super::identity::seed_request_identity;
use super::{
    cors, decline, encrypting, furnishing, gate, identity, owning, plex_linking, proxies, replacing,
};
use crate::app::Ctx;

/// The media server's administrator, and everything that signs in with it: who may
/// read the server from a browser, the decline service's key, the request gate's
/// routes, and the request service pointed at the server.
///
/// The media server is whatever fills the identity source the request service asks
/// for, the stack's or a plugin's, so a server standing in for the bundled one is set up
/// on the same terms with an administrator's password of its own.
pub(super) async fn seed_media_server(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
    (baseline, kept_off): (
        &mut crate::baseline::Baseline,
        &std::collections::BTreeSet<String>,
    ),
    data_root: Option<&std::path::Path>,
) -> Vec<crate::seed::Wiring> {
    // Boxed, because it is carried across every await of the passes below.
    let server = crate::app::targets::MediaServer::of(fillers)
        .filter(|server| !owning::off(fillers, &server.filler, kept_off))
        .map(Box::new);
    let server = server.as_deref();

    // The media server as the request service's identity source: one household account,
    // not two. In two halves, because what the request service is pointed at may need
    // the first: the server has no key to read, so its administrator's password is
    // minted and recorded here, and the request gate's key below is minted with it.
    let mut wirings = Vec::new();
    let admin = ctx
        .step(identity::seed_media_server_admin(ctx, server))
        .await;

    wirings.extend(
        ctx.step(furnishing::seed_furnishing(
            ctx, fillers, baseline, kept_off, data_root,
        ))
        .await,
    );

    // Which origins a browser may read the media server from: the front door's alone.
    // After the identity's first half, because that is what records the administrator
    // credential this is written with.
    wirings.extend(
        ctx.step(cors::seed_cors(ctx, services, fillers, server))
            .await,
    );
    wirings.extend(ctx.step(encrypting::seed_internal_tls(ctx, server)).await);

    // The decline service's key, minted in the server the decline service names.
    wirings.extend(
        ctx.step(Box::pin(decline::seed_decline_key(ctx, services, fillers)))
            .await,
    );

    // What the request service trusts for plex.tv in fronted mode, ahead of the gate's
    // routes, which answer for plex.tv under it.
    wirings.extend(ctx.step(plex_linking::seed_fronting(ctx, fillers)).await);

    // The request gate's routes, with the same session.
    wirings.extend(
        ctx.step(Box::pin(gate::seed_gate_routes(
            ctx, services, fillers, server,
        )))
        .await,
    );

    // A replacement of the media server's internal certificate taken as far as the holders
    // handed its SHA-256 just above let it go.
    let stack = replacing::Stack { services, fillers };
    wirings.extend(
        ctx.step(Box::pin(replacing::advanced(ctx, stack, server)))
            .await,
    );

    // The second half: the request service pointed at the media server, through the
    // gate where the stack runs one, whose routes the step above wrote.
    //
    // Ahead of everything that talks to the request service, because this is what
    // gives it an owner. A request service with none refuses the credential, and a
    // pass that asked it for anything first would report a fresh stack as broken and
    // then, in the same run, fix what it had just reported.
    let (identity_wirings, identity_records) = ctx
        .step(seed_request_identity(
            ctx, services, fillers, baseline, server, admin,
        ))
        .await;
    baseline.merge(&identity_records);
    wirings.extend(identity_wirings);

    // Which address the media server believes about the client: the door's alone. Last,
    // because a change to it is read only when the server starts again, and everything
    // above talks to the server.
    let door = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .and_then(|manifest| crate::app::project::topology(ctx, &manifest).ok())
        .and_then(|topology| crate::screening::door::upstream(&topology));
    wirings.extend(ctx.step(proxies::seed_proxies(ctx, door, server)).await);
    wirings
}
