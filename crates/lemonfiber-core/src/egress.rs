//! The egress lemonfiber writes beside each service that declares `egress`: a container
//! answering `CONNECT` to the hosts it is handed and to no other, the one way out of the
//! machine its service has. The service is given no route off the host of its own.

use lemonfiber_manifest::container::egressed::{Egress, Opens};

/// Every refusal a start answers with for a service declaring egress: one it names that no
/// egress can be written for.
pub const REFUSALS: [crate::error::Code; 1] = [crate::error::codes::stack::SERVICE_UNEGRESSED];

/// What an egress's id is its service's id followed by.
pub const SUFFIX: &str = "-egress";

/// The variable the egress reads the hosts it carries its service to from.
pub const HOSTS: &str = "EGRESS_HOSTS";

/// The variable the egress reads the addresses of the engine's host from, comma-separated,
/// which it carries its service to no name standing for.
pub const HOST_ADDRESSES: &str = "EGRESS_HOST_ADDRESSES";

/// The port the egress answers on.
pub const PORT: u16 = 3128;

/// The variable naming the proxy a service declaring egress reaches outside the machine
/// through.
pub const PROXY: &str = "HTTPS_PROXY";

/// The variable naming the hosts that service reaches without its egress.
pub const BYPASS: &str = "NO_PROXY";

/// The names a container calls itself by, which no service reaches through its egress.
const LOCAL: [&str; 2] = ["localhost", "127.0.0.1"];

/// The memory an egress is held to, in MiB.
pub const MEMORY_MIB: u32 = 32;

/// How many processes an egress may hold at once.
pub const PROCESSES: u32 = 64;

/// What the operator sets each setting an `opens` names to, to open it; any spelling a
/// switch reads as on opens it too.
pub const OPEN: &str = "on";

/// What separates the hosts in [`HOSTS`].
const BETWEEN: &str = ",";

/// The id of the egress written beside `service`.
#[must_use]
pub fn of(service: &str) -> String {
    format!("{service}{SUFFIX}")
}

/// What [`PROXY`] names for a service carried through the egress `egress`.
#[must_use]
pub fn proxy(egress: &str) -> String {
    format!("http://{egress}:{PORT}")
}

/// What [`BYPASS`] names for a service reaching each of `beside` in the stack directly:
/// the container itself, then each of them, separated by a comma.
#[must_use]
pub fn bypass(beside: &[String]) -> String {
    LOCAL
        .into_iter()
        .chain(beside.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(BETWEEN)
}

/// Whether `opens` is open, as `setting` answers the operator's values: where it names
/// settings, every one switched on, and where it names a Plex link mode, the stack's
/// link in that mode.
#[must_use]
pub fn is_open(opens: &Opens, setting: &dyn Fn(&str) -> Option<String>) -> bool {
    match &opens.plex_link {
        Some(mode) => crate::plex_link::Mode::held(setting(crate::plex_link::SETTING).as_deref())
            .is_some_and(|held| held.word() == mode),
        None => {
            !opens.settings.is_empty()
                && opens.settings.iter().all(|named| {
                    setting(named).is_some_and(|value| crate::config::reads_as_on(&value))
                })
        }
    }
}

/// The hosts `egress` hands its egress as [`HOSTS`], as `setting` answers which of its
/// `opens` are open: sorted, each once, separated by a comma.
#[must_use]
pub fn hosts(egress: &Egress, setting: &dyn Fn(&str) -> Option<String>) -> String {
    egress
        .handed(|opens| is_open(opens, setting))
        .into_iter()
        .collect::<Vec<_>>()
        .join(BETWEEN)
}

/// Why no egress can be written for a service declaring one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unegressed {
    /// Another service holds the id its egress would run under.
    Taken,
    /// This build's bundle pins no image for an egress to run.
    Unpinned,
    /// The addresses of the engine's host are not known, so its egress could not refuse
    /// them.
    Unaddressed,
}

impl Unegressed {
    /// Why `service` is not started, in words naming it.
    #[must_use]
    pub fn why(self, service: &str) -> String {
        match self {
            Self::Taken => format!(
                "{service} declares egress, and another service is named {}, the id its egress \
                 runs under",
                of(service)
            ),
            Self::Unpinned => format!(
                "{service} declares egress, and this build's bundle pins no image for its egress \
                 to run"
            ),
            Self::Unaddressed => format!(
                "{service} declares egress, and the addresses of the engine's host are not \
                 known, so its egress could not refuse them"
            ),
        }
    }
}

#[cfg(test)]
mod tests;
