//! What a browser lacks to play anything from this stack.

use lemonfiber_bundled::PINNED;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::stream::guard;

use crate::app::Ctx;
use crate::error::codes::play::{NO_BROWSER_ROUTE, PASSLESS};
use crate::error::{Code, Remedy};
use crate::pass::SERVICE;
use crate::ports::docker::Lifecycle;

use super::door::Unrouted;

/// What a browser lacks to play anything from this stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lacking {
    /// An address of the front door with a certificate it trusts.
    Route(Unrouted),
    /// A pass, since the pass service has no key or does not run.
    Pass,
    /// An answer: the engine would not say whether the pass service runs.
    Answer,
}

impl Lacking {
    /// What is lacking, as the operator is told it.
    #[must_use]
    pub(crate) fn said(&self) -> &str {
        match self {
            Self::Route(unrouted) => unrouted.said(),
            Self::Pass => {
                "The pass service, which confirms that a browser may play a title, does not run."
            }
            Self::Answer => {
                "The engine would not say whether the pass service runs, so lemonfiber cannot \
                 tell whether a browser can play anything."
            }
        }
    }

    /// The code it is raised under.
    #[must_use]
    pub(crate) const fn code(&self) -> Code {
        match self {
            Self::Route(_) => NO_BROWSER_ROUTE,
            Self::Pass | Self::Answer => PASSLESS,
        }
    }

    /// The way out of it.
    #[must_use]
    pub(crate) fn remedy(&self) -> Remedy {
        match self {
            Self::Route(Unrouted::Unread) => {
                Remedy::new("Read what is wrong with the stack or the record of its plugins")
                    .with_detail("lemonfiber plugin installed")
            }
            Self::Route(Unrouted::Proxy) => {
                installing("Install the household's proxy", front::CAPABILITY)
            }
            Self::Route(Unrouted::Guard) => {
                installing("Install the door plugin", guard::CAPABILITY)
            }
            Self::Route(Unrouted::Contested(contested)) => {
                Remedy::new("Choose which one guards the media server's streams")
                    .with_detail(contested.choosing.clone())
            }
            Self::Route(Unrouted::Domain) => Remedy::new(
                "Record a domain whose addresses point at this machine",
            )
            .with_detail(format!(
                "lemonfiber settings set {}=<domain>",
                lemonfiber_manifest::container::DOMAIN
            )),
            Self::Pass => Remedy::new(
                "Start the stack again, which starts the pass service or says why it is left out",
            )
            .with_detail("lemonfiber up"),
            Self::Answer => Remedy::new("Check that Docker runs").with_detail("lemonfiber doctor"),
        }
    }
}

/// The way out `action` says, with the command installing the first part this build carries
/// that fills `capability`.
fn installing(action: &str, capability: &str) -> Remedy {
    PINNED
        .iter()
        .filter(|part| part.fills.contains(&capability))
        .take(1)
        .fold(Remedy::new(action), |remedy, part| {
            remedy.with_detail(format!(
                "lemonfiber plugin install {}",
                part.first_party.plugin
            ))
        })
}

/// What a browser lacks to play anything from this stack, or nothing where it plays.
pub(crate) async fn lacking(ctx: &Ctx) -> Option<Lacking> {
    if let Err(unrouted) = super::door::routed(ctx) {
        return Some(Lacking::Route(unrouted));
    }
    if crate::app::project::passing::key(ctx).is_none() {
        return Some(Lacking::Pass);
    }
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Some(Lacking::Answer);
    };
    let runs = containers
        .iter()
        .any(|one| one.service == SERVICE && one.lifecycle == Lifecycle::Running);
    (!runs).then_some(Lacking::Pass)
}

#[cfg(test)]
mod tests;
