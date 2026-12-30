//! Which two containers this check is about, and whether there are two.
//!
//! Resolved from the manifest by the shape a service takes and the network it runs
//! inside, rather than by name: a stack whose tunnel is called anything at all is read
//! the same way, where a check that matched on names would quietly not apply to it
//! while reporting that everything is fine.
//!
//! The interesting answer is the one that resolves nothing, because it is two
//! situations wearing the same shape — a client with nothing containing it, and no
//! client at all. Telling them apart is the difference between a warning worth
//! reading and a sentence about a risk this stack cannot run.

use lemonfiber_manifest::{Manifest, Protocol};

/// The two containers the check compares: the tunnel and the client contained
/// by it. The stack declares one pair, and a service standing in for either makes another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    /// The service that provides the tunnel.
    pub gateway: String,
    /// The download client whose traffic must traverse it.
    pub client: String,
    /// What the stack calls the gateway in front of an operator.
    ///
    /// Beside the id rather than instead of it: a finding's words name the service the
    /// way the operator knows it, and the commands a remedy offers take the id.
    pub gateway_name: String,
    /// What the stack calls the client in front of an operator.
    pub client_name: String,
}

/// Whether this stack declares something that downloads torrents.
///
/// Asked only where no pair resolved, to tell "nothing contains the client" from
/// "there is no client". The gateway itself is excluded by its shape rather than by
/// name, the same way the pair is resolved, so a stack that names its tunnel something
/// else is read the same way.
pub(super) fn torrent_client(manifest: &Manifest) -> bool {
    let torrent: Vec<&str> = manifest
        .profiles
        .iter()
        .filter(|profile| profile.protocol == Some(Protocol::Torrent))
        .map(|profile| profile.id.as_str())
        .collect();
    manifest
        .services
        .iter()
        .any(|service| torrent.contains(&service.profile.as_str()) && !service.guards_egress())
}

/// The tunnel gateway and the download client contained by it, recognised by the
/// manifest's shapes rather than by name, so support is not tied to one provider or one
/// image.
///
/// The gateway is the torrent-profile service taking the egress guard's shape; the
/// client is the torrent-profile service running inside its network.
pub(crate) fn resolve_pair(manifest: &Manifest) -> Option<Pair> {
    let torrent: Vec<&str> = manifest
        .profiles
        .iter()
        .filter(|profile| profile.protocol == Some(Protocol::Torrent))
        .map(|profile| profile.id.as_str())
        .collect();

    let gateway = manifest
        .services
        .iter()
        .find(|service| torrent.contains(&service.profile.as_str()) && service.guards_egress())?;

    let client = manifest.services.iter().find(|service| {
        torrent.contains(&service.profile.as_str())
            && service
                .inside(&manifest.services)
                .is_some_and(|host| host.id == gateway.id)
    })?;

    Some(Pair {
        gateway: gateway.id.clone(),
        client: client.id.clone(),
        gateway_name: gateway.name.clone(),
        client_name: client.name.clone(),
    })
}
