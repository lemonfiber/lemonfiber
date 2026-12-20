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
}

/// Each stand-in the services of `manifest` name, read from beneath `root`; a file the
/// manifest names outside it is left to the manifest's own refusal.
///
/// # Errors
///
/// Each one that is absent, reached through a link, not a plain file or not a stand-in,
/// each answering over TLS for a service that names no `trusts`, and each that one port
/// cannot answer beside another: one over TLS and one in the clear, or one host stood in
/// for twice differently.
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
                }),
                Err(message) => refused.push(Violation {
                    location: location.clone(),
                    message,
                }),
            }
        }
    }
    refused.extend(unshared(&stood));
    if refused.is_empty() {
        Ok(stood)
    } else {
        Err(refused)
    }
}

/// Each of `stood` that its port cannot answer beside one named before it: the hosts on
/// one port are answered by one stand-in, so all over TLS or all in the clear, and a host
/// named on it twice is stood in for alike.
fn unshared(stood: &[Stood]) -> Vec<Violation> {
    let way = |one: &Stood| {
        if one.stand_in.tls {
            "over TLS"
        } else {
            "in the clear"
        }
    };
    stood
        .iter()
        .enumerate()
        .filter_map(|(at, one)| {
            let port = one.stand_in.port;
            let before = stood.get(..at).unwrap_or_default();
            let on_port = || before.iter().filter(|other| other.stand_in.port == port);
            let message = if let Some(other) =
                on_port().find(|other| other.stand_in.tls != one.stand_in.tls)
            {
                format!(
                    "stands in for {} {} and {} {} on port {port}, which one port does not \
                     answer both ways",
                    other.host,
                    way(other),
                    one.host,
                    way(one)
                )
            } else {
                let other = on_port().find(|other| {
                    other.host.eq_ignore_ascii_case(&one.host) && other.stand_in != one.stand_in
                })?;
                format!(
                    "stands in for {} on port {port} other than service {} stands in for it",
                    one.host, other.service
                )
            };
            Some(Violation {
                location: format!("service {}.stand_ins", one.service),
                message,
            })
        })
        .collect()
}

/// What is wrong with any stand-in the services of `manifest` name beneath `root`.
#[must_use]
pub(crate) fn refused(manifest: &Manifest, root: &Path, confined: &dyn Confined) -> Vec<Violation> {
    stood(manifest, root, confined).err().unwrap_or_default()
}

#[cfg(test)]
mod tests;
