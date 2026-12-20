//! The stand-ins a plugin's services name for the hosts outside the stack they reach, each
//! read from its file beneath the plugin's source.

use std::path::Path;

use crate::ports::filesystem::{Beneath, Confined};
use lemonfiber_plugin::standing_in::{beneath, read, StoodFor};
use lemonfiber_plugin::{Manifest, Violation};

/// One host a service reaches, and what stands in for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stood {
    /// The service that reaches it.
    pub(crate) service: String,
    /// The host.
    pub(crate) host: String,
    /// What stands in for it.
    pub(crate) stand_in: StoodFor,
    /// Where the service's image trusts the certificate bundle it reads, where it says.
    pub(crate) trusts: Option<String>,
    /// Each variable a service is told its address in, as its `stand_in_env` names it.
    pub(crate) told: Vec<Told>,
}

/// One variable a service is told a stand-in's address in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Told {
    /// The service told it.
    pub(crate) service: String,
    /// The variable.
    pub(crate) name: String,
}

/// The scheme of the address a stand-in answering over TLS is told by.
const SECURE: &str = "https";

/// The scheme of the address a stand-in answering in the clear is told by.
const CLEAR: &str = "http";

impl Stood {
    /// Where the service reaches the stand-in, as `<scheme>://<host>:<port>`.
    pub(crate) fn address(&self) -> String {
        let scheme = if self.stand_in.tls { SECURE } else { CLEAR };
        format!("{scheme}://{}:{}", self.host, self.stand_in.port)
    }
}

/// Each variable a service of `manifest` is told the address of `service`'s stand-in for
/// `host` in: its own `stand_in_env`, and that of each service fronting it.
fn told(manifest: &Manifest, service: &str, host: &str) -> Vec<Told> {
    manifest
        .services
        .iter()
        .filter(|one| one.id == service || one.fronts.as_deref() == Some(service))
        .flat_map(|one| {
            one.stand_in_env
                .iter()
                .filter(|(_, named)| *named == host)
                .map(|(name, _)| Told {
                    service: one.id.clone(),
                    name: name.clone(),
                })
        })
        .collect()
}

/// Each stand-in the services of `manifest` name, read from beneath `root`; a file the
/// manifest names outside it is left to the manifest's own refusal.
///
/// # Errors
///
/// Each one that is absent, reached through a link, not a plain file or not a stand-in,
/// and each answering over TLS for a service that names no `trusts`.
pub(crate) fn stood(
    manifest: &Manifest,
    root: &Path,
    confined: &dyn Confined,
) -> Result<Vec<Stood>, Vec<Violation>> {
    let mut stood = Vec::new();
    let mut refused = Vec::new();
    for service in &manifest.services {
        let location = format!("service {}.stand_ins", service.id);
        for (host, file) in service.stand_ins.iter().filter(|(_, file)| beneath(file)) {
            let read = match confined.read(&root.join(file), root) {
                Beneath::Read(text) => read(text.as_bytes())
                    .map_err(|why| format!("stands in for {host} with {file}, which {why}")),
                Beneath::Absent => Err(format!(
                    "stands in for {host} with {file}, which is not there"
                )),
                Beneath::Escaped => Err(format!(
                    "stands in for {host} with {file}, which is reached through a link or is \
                     not a plain file"
                )),
            };
            match read {
                Ok(one) if one.tls && service.trusts.is_none() => refused.push(Violation {
                    location: location.clone(),
                    message: format!(
                        "stands in for {host} over TLS, and the service names no trusts to \
                         mount the authority it answers under at"
                    ),
                }),
                Ok(one) => stood.push(Stood {
                    service: service.id.clone(),
                    host: host.clone(),
                    stand_in: one,
                    trusts: service.trusts.clone(),
                    told: told(manifest, &service.id, host),
                }),
                Err(message) => refused.push(Violation {
                    location: location.clone(),
                    message,
                }),
            }
        }
    }
    if refused.is_empty() {
        Ok(stood)
    } else {
        Err(refused)
    }
}

/// What is wrong with any stand-in the services of `manifest` name beneath `root`.
#[must_use]
pub(crate) fn refused(manifest: &Manifest, root: &Path, confined: &dyn Confined) -> Vec<Violation> {
    stood(manifest, root, confined).err().unwrap_or_default()
}

#[cfg(test)]
mod tests;
