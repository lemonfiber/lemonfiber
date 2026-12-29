//! The metrics renderer, held to the dashboards the stack generates and the datasource it
//! reads the core's store through, and started again where it takes them up only then.

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_ports::service::Handed;

use super::restarting::Restarting;
use crate::app::targets::{spoken, Spoken};
use crate::app::Ctx;
use crate::listener::Drawing;
use crate::ports::service::Applied;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What the report calls this connection.
const CONNECTION: &str = "The metrics renderer's dashboards";

/// Hold the renderer among `fillers` to the generated dashboards, provisioning it again only
/// where it holds others or its key no longer fits, or always where `whole`: nothing where
/// nothing fills `metrics.render` or its filler cannot be asked.
pub(super) async fn seed_renderer(ctx: &Ctx, fillers: &Fillers, whole: bool) -> Option<Wiring> {
    let (filler, _) = fillers.filling(render::CAPABILITY)?;
    let adapter = match spoken(ctx, filler, render::CAPABILITY, render::MAJOR).await {
        Spoken::Over(adapter) => adapter,
        Spoken::Unanswered | Spoken::Not => return None,
    };
    let tool = Restarting::of(fillers, filler, adapter.clone());
    if let Some(reason) = tool.away(ctx).await {
        let state = State::Skipped { reason };
        return Some(Wiring::settled(CONNECTION.to_owned(), state));
    }
    let handed = crate::automations::rendering_seeded(ctx, &render::Adapter(adapter), whole).await;
    let state = match handed {
        Ok(Handed::Unchanged) => State::AlreadyWired,
        Ok(Handed::Changed) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: None,
        },
        Ok(Handed::OnRestart) if ctx.dry_run => tool.would(None, CONNECTION),
        Ok(Handed::Changed) => State::Wired,
        Ok(Handed::OnRestart) => tool.taken_up(ctx, Ok(Applied::OnRestart)).await,
        Err(detail) => State::Failed { detail },
    };
    Some(Wiring::settled(CONNECTION.to_owned(), state))
}

/// Hold the renderer to the dashboards the stack generates, as seeding does, where one fills
/// `metrics.render` and can be asked.
pub(crate) async fn follow(ctx: &Ctx) {
    if let Some((_, _, fillers)) = super::managed(ctx) {
        let _ = Box::pin(seed_renderer(ctx, &fillers, false)).await;
    }
}

/// Provision the renderer again from the dashboards the stack generates, as regenerating
/// does, and say how that came out: nothing where the stack or the record of what is
/// installed cannot be read, or nothing fills `metrics.render`.
pub(crate) async fn rerender(ctx: &Ctx) -> Option<State> {
    let (_, _, fillers) = super::managed(ctx)?;
    let _served = Box::pin(super::listening::served(ctx, Drawing::First)).await;
    seed_renderer(ctx, &fillers, true)
        .await
        .map(|wiring| wiring.state)
}
