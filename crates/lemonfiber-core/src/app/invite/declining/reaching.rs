//! Whether the service behind the page can do its work: it sets a password and takes an
//! invitation back at the media server, so it has to reach that server.
//!
//! The service says so itself where it can. One from before that is judged by the engine: which
//! networks its container and the server's are really on, whatever the project says.

use crate::app::targets::MediaServer;
use crate::app::Ctx;
use crate::error::{codes, Problem, Remedy};
use crate::ports::docker::Container;
use crate::ports::service::{Declining, Reaching};
use crate::wiring::{Filler, Fillers};

/// The minor of `invite.decline` the service says from whether it reaches its media server.
const SAID_FROM: u32 = 3;

/// Refuse where `filler`, the service `declining` asks, cannot reach the media server, and answer
/// whether that could not be checked.
///
/// # Errors
///
/// Where it says that it cannot, does not say, or shares no network with that server. Where an
/// older one is asked and the engine does not tell, nothing is refused and that is answered.
pub(super) async fn asked(
    ctx: &Ctx,
    fillers: &Fillers,
    (filler, declining): (&Filler, &dyn Declining),
) -> Result<bool, Box<Problem>> {
    let Some(server) = MediaServer::of(fillers) else {
        return Ok(true);
    };
    if super::from_before(filler, SAID_FROM) {
        return match shared(ctx, &filler.id, server.id()).await {
            Some(true) => Ok(false),
            None => Ok(true),
            Some(false) => {
                let why = format!("it is on no network {} is on", server.name());
                Err(Box::new(out_of_reach(filler, &server, (&why, false))))
            }
        };
    }
    let reaching = declining
        .reaches()
        .await
        .map_err(|_| Box::new(super::unanswered(filler)))?;
    let (why, may_be_down) = match reaching {
        Reaching::Answered => return Ok(false),
        Reaching::Silent => (format!("{} does not answer it", server.name()), true),
        Reaching::Refused => (
            format!("{} does not take the key it holds", server.name()),
            false,
        ),
        Reaching::Unheld => (
            format!("it was handed no key of {} yet", server.name()),
            false,
        ),
    };
    Err(Box::new(out_of_reach(filler, &server, (&why, may_be_down))))
}

/// Whether the containers of the services `one` and `other` are on a network together, nothing
/// where the engine does not tell on which either of them is.
async fn shared(ctx: &Ctx, one: &str, other: &str) -> Option<bool> {
    let project = &ctx.settings.project;
    let containers = ctx.seams.engine.list(project).await.ok()?;
    let one = networks(&containers, one)?;
    let other = networks(&containers, other)?;
    Some(one.iter().any(|network| other.contains(network)))
}

/// The networks the container of `service` is on, those of the one it runs inside where it runs
/// inside another's.
fn networks<'c>(containers: &'c [Container], service: &str) -> Option<&'c [String]> {
    let own = containers
        .iter()
        .find(|container| container.service == service && !container.one_off)?;
    let at = match own.inside.as_deref() {
        Some(host) => containers.iter().find(|container| container.id == host)?,
        None => own,
    };
    (!at.networks.is_empty()).then_some(at.networks.as_slice())
}

/// Said where `filler` cannot do its work at `server`, as `why` says, with what helps: starting
/// that server first only where it `may_be_down`.
fn out_of_reach(
    filler: &Filler,
    server: &MediaServer,
    (why, may_be_down): (&str, bool),
) -> Problem {
    let name = &filler.name;
    let start = Remedy::new(format!("Start {}, then run this again", server.name()))
        .with_detail(format!("lemonfiber up --service {}", server.id()));
    let connect = |said: &str| Remedy::new(said).with_detail("lemonfiber seed");
    let (first, second) = if may_be_down {
        let runs = "Where it runs already, connect the two again, then run this again";
        (start, Some(connect(runs)))
    } else {
        (connect("Connect the two again, then run this again"), None)
    };
    let problem = Problem::new(
        codes::invite::OUT_OF_REACH,
        format!(
            "{name} cannot reach {}, where the account is: {why}",
            server.name()
        ),
        "Nothing was made or reset. Whoever is invited chooses their password on its page, and \
         that page could not set it",
        first,
    );
    match second {
        Some(second) => problem.or_try(second),
        None => problem,
    }
}

#[cfg(test)]
mod tests;
