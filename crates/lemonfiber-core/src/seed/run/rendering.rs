//! The metrics renderer, held to the dashboards the stack generates and the datasource it
//! reads the core's store through, and started again where it takes them up only then.

use futures_util::future::OptionFuture;
use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_ports::service::Handed;

use super::restarting::Restarting;
use crate::app::plugins::granting::reaching::{every_here, reached, Reaching};
use crate::app::targets::{spoken, Spoken};
use crate::app::{engine, Ctx};
use crate::listener::Drawing;
use crate::ports::service::Applied;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What the report calls this connection.
const CONNECTION: &str = "The metrics renderer's dashboards";

/// Hold the renderer among `fillers` to the generated dashboards, provisioning it again only
/// where it holds others or its key no longer fits, or always where `whole`: nothing where
/// nothing fills `metrics.render` or its filler cannot be asked, and nothing asked of it where
/// `reaching` has it or the renderer it fronts behind a fence the operator has not opened to
/// the core.
pub(super) async fn seed_renderer(
    ctx: &Ctx,
    fillers: &Fillers,
    reaching: &[Reaching],
    whole: bool,
) -> Option<Wiring> {
    let (filler, _) = fillers.filling(render::CAPABILITY)?;
    let mut services = vec![filler.id.as_str()];
    services.extend(filler.fronts.as_deref());
    let told = match reached(ctx, reaching, &services) {
        Ok(told) => told,
        Err(state) => return Some(Wiring::settled(CONNECTION.to_owned(), state)),
    };
    let adapter = match spoken(ctx, filler, render::CAPABILITY, render::MAJOR).await {
        Spoken::Over(adapter) => adapter,
        Spoken::Unanswered | Spoken::Not => return None,
    };
    let tool = Restarting::of(fillers, filler, adapter.clone());
    let renderer = render::Adapter(adapter);
    let handed =
        crate::automations::rendering_seeded(ctx, (&filler.id, &renderer, &told), whole).await;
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

/// What provisioning the renderer again is called where it holds the stack.
const RENDERING: &str = "metrics";

/// Provision the renderer again from the dashboards the stack generates, as regenerating
/// does, and say how that came out: nothing where the stack or the record of what is
/// installed cannot be read, or nothing fills `metrics.render`. The stack is held while a key is
/// made, as [`super::fenced::seeded`] holds it.
pub(crate) async fn rerender(ctx: &Ctx) -> Option<State> {
    let (_, _, fillers) = super::managed(ctx)?;
    let _served = Box::pin(super::listening::served(ctx, Drawing::First)).await;
    let claim = match engine::claimed(ctx, RENDERING).await {
        Ok(claim) => claim,
        Err(held) => {
            return Some(State::Failed {
                detail: held.summary,
            })
        }
    };
    let fillers = &fillers;
    let seeded = every_here(ctx).ok().map(|reaching| {
        Box::pin(async move { seed_renderer(ctx, fillers, &reaching, true).await })
    });
    let wiring = OptionFuture::from(seeded).await.flatten();
    engine::released(claim).await;
    wiring.map(|wiring| wiring.state)
}
