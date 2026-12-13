//! How the request service reaches hosts outside the machine: the proxy it goes through,
//! the hosts that proxy carries it to, and the hosts it reaches without it.

use std::collections::BTreeSet;

use async_trait::async_trait;

use super::Failure;

/// Where the request service goes to reach hosts outside the machine.
#[derive(
    Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct RouteOut {
    /// The proxy it reaches hosts outside the machine through, as `http://<host>:<port>`;
    /// none where nothing carries it to any of them.
    pub proxy: Option<String>,
    /// The hosts that proxy carries it to.
    pub carried: BTreeSet<String>,
    /// The hosts it reaches without the proxy.
    pub direct: BTreeSet<String>,
}

/// Holding the request service to the one way out of the machine it is given.
#[async_trait]
pub trait RoutingOut: Send + Sync {
    /// The proxy it reaches hosts outside the machine through, the hosts that proxy
    /// carries it to, and the hosts it reaches without it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn route_out(&self) -> Result<RouteOut, Failure>;

    /// Write `route`'s proxy and the hosts it reaches without it into its own settings,
    /// switch off each of its own fetches from a host the proxy does not carry it to, and
    /// switch on each from one it does. Where `route` names no proxy, every one of its own
    /// fetches from a host outside the machine is switched off, and each host it reaches
    /// without a proxy stays reached.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn set_route_out(&self, route: &RouteOut) -> Result<(), Failure>;
}
