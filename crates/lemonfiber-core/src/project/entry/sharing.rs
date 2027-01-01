//! What a service sharing another's network namespace leaves to the one holding it: the name
//! this machine is reached by, and being created again with it.

use super::{Entry, HEALTHY, Waiting, literal};
use crate::topology::Placed;

/// What the engine resolves to this machine from inside a container.
const HOST_GATEWAY: &str = "host-gateway";

impl Entry {
    /// Wait for `root`, the service holding the network namespace it runs in, to be
    /// healthy, and be restarted whenever it is, where it runs inside another that is not
    /// `root` itself as `placed` says: a namespace created again leaves behind everything
    /// still joined to the one it replaced.
    pub(crate) fn restarts_with(&mut self, root: Option<&str>, placed: &Placed) {
        let Some(root) =
            root.filter(|root| matches!(placed, Placed::Inside(host) if host.as_str() != *root))
        else {
            return;
        };
        self.depends_on.insert(
            literal(root),
            Waiting {
                condition: HEALTHY,
                restart: true,
            },
        );
    }

    /// Resolve the name containers reach this machine by.
    pub(crate) fn reach_host(&mut self) {
        self.extra_hosts = host_named();
    }
}

/// The name containers reach this machine by, resolved to the engine's gateway to it.
pub(super) fn host_named() -> Vec<String> {
    vec![format!("{}:{HOST_GATEWAY}", crate::notify::events::HOST)]
}
