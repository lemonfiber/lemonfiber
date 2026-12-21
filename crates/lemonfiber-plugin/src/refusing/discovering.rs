//! The link-local discovery a service declares it sends whatever its settings say, which
//! the fence its recording holds it inside drops.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use crate::schema::Service;
use crate::Violation;

/// The kind naming each UDP address and port discovery is sent to.
const UDP: &str = "udp";

/// The kind naming each address IGMP is sent to.
const IGMP: &str = "igmp";

/// The most entries a service's discovery holds, of both kinds together.
const MOST: usize = 16;

/// The block of link-local multicast addresses no router forwards, and its prefix length.
const LINK_LOCAL: (Ipv4Addr, u32) = (Ipv4Addr::new(224, 0, 0, 0), 24);

/// The group SSDP searches are sent to.
const SSDP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);

/// What every refusal of an address beyond the link says may be named.
const NAMED: &str =
    "only 224.0.0.0/24 and 239.255.255.250, and 255.255.255.255 under udp alone, reach no \
     further than the link";

/// Whether each entry of `service`'s discovery reads as its kind is written, names an
/// address no router forwards, is named once, and the two kinds hold at most 16 entries.
pub(super) fn declared(service: &Service, found: &mut Vec<Violation>) {
    let mut held = 0_usize;
    for (kind, entries) in &service.discovery {
        let location = format!("service {}.discovery.{kind}", service.id);
        let mut refused = |message: String| {
            found.push(Violation {
                location: location.clone(),
                message,
            });
        };
        if kind != UDP && kind != IGMP {
            refused(format!(
                "is not `{UDP}` or `{IGMP}`, the two kinds of discovery a fence drops"
            ));
            continue;
        }
        let mut seen = BTreeSet::new();
        for entry in entries {
            held += 1;
            if held == MOST + 1 {
                refused(format!(
                    "names {entry} past the {MOST} entries a service's discovery holds"
                ));
            }
            if !seen.insert(entry.as_str()) {
                refused(format!("names {entry} twice"));
                continue;
            }
            let address = if kind == UDP {
                addressed(entry)
            } else {
                entry.parse().ok()
            };
            let Some(address) = address else {
                refused(format!(
                    "names {entry}, which does not read as {}",
                    if kind == UDP {
                        "an IPv4 address and a port from 1 to 65535"
                    } else {
                        "an IPv4 address"
                    }
                ));
                continue;
            };
            if !(linked(address) || (kind == UDP && address == Ipv4Addr::BROADCAST)) {
                refused(format!(
                    "names {entry}, an address beyond the link: {NAMED}"
                ));
            }
        }
    }
}

/// The address of `entry` written `<address>:<port>`, its port in decimal from 1 to 65535
/// with no leading zero; none where it does not read so.
fn addressed(entry: &str) -> Option<Ipv4Addr> {
    let (address, port) = entry.split_once(':')?;
    let read = (!port.starts_with('0') && port.bytes().all(|digit| digit.is_ascii_digit()))
        .then(|| port.parse::<u16>().ok())
        .flatten()
        .filter(|port| *port > 0);
    read.and_then(|_| address.parse().ok())
}

/// Whether `address` is the SSDP group or link-local multicast, which no router forwards.
fn linked(address: Ipv4Addr) -> bool {
    let (block, length) = LINK_LOCAL;
    let mask = u32::MAX << (u32::BITS - length);
    address == SSDP || u32::from(address) & mask == u32::from(block)
}

#[cfg(test)]
mod tests;
