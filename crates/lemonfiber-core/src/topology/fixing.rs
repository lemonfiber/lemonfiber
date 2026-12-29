//! The subnets and addresses the guard's own networks are fixed at.

use std::net::Ipv4Addr;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::proxy::front;

use super::{Subnet, DOOR_ON_MEDIA, DOOR_ON_PROXY, MEDIA_SUBNET, PROXY_ON_PROXY, PROXY_SUBNET};

/// The fixed subnet and addresses one ask's network carries.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fixing {
    /// The subnet.
    pub(super) subnet: Subnet,
    /// The asker's address.
    pub(super) asker: Ipv4Addr,
    /// The reached service's address, where it holds one.
    pub(super) reached: Option<Ipv4Addr>,
    /// Whether the asker reaches the upstream of an adapter the ask reaches as well, which
    /// joins the same network.
    pub(super) past_an_adapter: bool,
}

/// What an ask's network fixes: the door's asks of the proxy and of the media server,
/// and nothing else.
pub(super) fn fixing(guard: Option<&str>, asker: &str, capability: &str) -> Option<Fixing> {
    if guard != Some(asker) {
        return None;
    }
    match capability {
        front::CAPABILITY => Some(Fixing {
            subnet: PROXY_SUBNET,
            asker: DOOR_ON_PROXY,
            reached: Some(PROXY_ON_PROXY),
            past_an_adapter: false,
        }),
        serve::CAPABILITY => Some(Fixing {
            subnet: MEDIA_SUBNET,
            asker: DOOR_ON_MEDIA,
            reached: None,
            past_an_adapter: true,
        }),
        _ => None,
    }
}
