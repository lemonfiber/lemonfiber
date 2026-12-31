//! Telling each service that answers only the addresses it is told the name this machine has
//! now, where it was told another.

use super::Ctx;
use crate::app::engine::Containers;
use crate::app::project::{misnamed, named_again};
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::seed::{State, Wiring};

/// What the report calls this connection.
pub(super) const CONNECTION: &str = "The addresses services answer at";

/// What a service told another name than this machine has comes to.
struct Retold {
    /// Each such service that runs.
    services: Vec<String>,
    /// Why they were not told, where they were not.
    why: Option<crate::error::Reason>,
}

/// Tell each service that runs and was told another name the one this machine has now, making
/// its container again; nothing where every one was told it. A rehearsal tells none.
async fn told(ctx: &Ctx) -> Option<Retold> {
    let misnamed = misnamed(ctx).await;
    if misnamed.is_empty() {
        return None;
    }
    let living = Containers::read(ctx).await.living();
    let services: Vec<String> = misnamed
        .into_iter()
        .map(|one| one.service)
        .filter(|service| living.contains(service))
        .collect();
    if services.is_empty() {
        return None;
    }
    if ctx.dry_run {
        return Some(Retold {
            services,
            why: None,
        });
    }
    let stack = ctx.stack.manifest().map(|manifest| manifest.services);
    let register = crate::app::plugins::read_or_empty(ctx);
    named_again(ctx, &stack.unwrap_or_default(), register.installed()).await;
    let brought = crate::settings::restarting::brought_up(ctx, &services, &[]);
    let why = Box::pin(brought).await.err().map(|why| why.reason());
    Some(Retold { services, why })
}

/// [`told`], after an act that changed the stack: why it did not come through, where it did not.
pub(crate) async fn retold(ctx: &Ctx) -> Option<Unsettled> {
    let why = told(ctx).await?.why?;
    Some(Unsettled {
        step: CONNECTION.to_owned(),
        why,
        remedy: Remedy::new("Start the stack, which tries it again").with_detail("lemonfiber up"),
        kept: false,
    })
}

/// [`told`], as a seed says it.
pub(crate) async fn seed_names(ctx: &Ctx) -> Option<Wiring> {
    let Retold { services, why } = told(ctx).await?;
    let state = match why {
        _ if ctx.dry_run => State::WouldWire {
            yours: Some("the name this machine had".to_owned()),
            ours: Some("the name it has now".to_owned()),
        },
        Some(why) => State::Failed { detail: why.why() },
        None => State::Restarted {
            service: services.join(", "),
            left: None,
        },
    };
    Some(Wiring::settled(CONNECTION.to_owned(), state))
}
