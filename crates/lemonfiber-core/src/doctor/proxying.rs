//! Whether the stack's proxy publishes its own ports: only where a domain a network
//! resolves is recorded, so without one it says, as information, what records one.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};

/// The name this check's findings carry.
pub(crate) const CHECK: &str = "network.proxy-names";

/// The heading the findings are read under.
const TITLE: &str = "Whether the stack's proxy answers names";

/// The stack's proxy, by its service, and whether a domain a network resolves is
/// recorded.
pub(crate) struct ProxyCheck {
    /// The service the filler of `proxy.front` fronts, where the stack runs a proxy.
    proxy: Option<String>,
    /// Whether a domain a network resolves is recorded.
    named: bool,
}

impl ProxyCheck {
    /// A check over the stack's `proxy`, with a domain recorded where `named`.
    #[must_use]
    pub(crate) const fn new(proxy: Option<String>, named: bool) -> Self {
        Self { proxy, named }
    }

    /// What the check finds: skipped where no proxy runs, and otherwise which ports the
    /// proxy publishes.
    fn found(&self) -> Vec<Finding> {
        let Some(proxy) = &self.proxy else {
            return vec![Finding::in_category(
                Category::Network,
                CHECK,
                TITLE,
                Verdict::Skipped {
                    reason: "no proxy fronts the household's services".to_owned(),
                },
            )];
        };
        let note = if self.named {
            format!("{proxy} publishes its own ports for the names under the domain recorded")
        } else {
            format!(
                "{proxy} publishes only the port of each service it alone fronts; its own ports \
                 stay unpublished until a domain is recorded, with lemonfiber settings set \
                 {}=<domain>",
                lemonfiber_manifest::container::DOMAIN
            )
        };
        vec![
            Finding::in_category(
                Category::Network,
                CHECK,
                TITLE,
                Verdict::Pass { note: Some(note) },
            )
            .about(proxy),
        ]
    }
}

#[async_trait]
impl Check for ProxyCheck {
    fn category(&self) -> Category {
        Category::Network
    }

    async fn run(&self) -> Vec<Finding> {
        self.found()
    }
}

#[cfg(test)]
mod tests;
