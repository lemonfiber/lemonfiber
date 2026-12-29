//! A stopped container left tied to a network the engine holds no longer.

use lemonfiber_ports::docker::{Container, Network};

use super::running;
use crate::app::Ctx;
use crate::project::document::named;

/// Whether `container` is stopped and on a network of the project that is not among `held`,
/// or that is held as another of the same name: the engine ties a container to a network by
/// its id and refuses to start one whose network went. Not where `held` is nothing, the
/// engine not having said what it holds.
pub(super) async fn severed(ctx: &Ctx, container: &Container, held: Option<&[Network]>) -> bool {
    let Some(held) = held.filter(|_| !running(container)) else {
        return false;
    };
    let ours = named(&ctx.settings.project, "");
    ctx.seams
        .networks
        .endpoints(&container.id)
        .await
        .unwrap_or_default()
        .iter()
        .filter(|endpoint| endpoint.network.starts_with(&ours))
        .any(|endpoint| {
            held.iter()
                .find(|network| network.name == endpoint.network)
                .is_none_or(|network| !endpoint.id.is_empty() && endpoint.id != network.id)
        })
}
