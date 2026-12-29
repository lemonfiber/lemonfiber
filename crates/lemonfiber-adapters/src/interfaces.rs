//! Reading which addresses this machine's network interfaces hold.

use std::net::IpAddr;

use async_trait::async_trait;
use lemonfiber_ports::network::Interfaces;
use sysinfo::Networks;

/// This machine's own network interfaces.
pub struct Own;

#[async_trait]
impl Interfaces for Own {
    async fn held(&self) -> Vec<IpAddr> {
        tokio::task::spawn_blocking(listed)
            .await
            .unwrap_or_default()
    }
}

/// Every address an interface holds, on a thread that may block.
fn listed() -> Vec<IpAddr> {
    Networks::new_with_refreshed_list()
        .iter()
        .flat_map(|networks| networks.iter())
        .flat_map(|(_, network)| network.ip_networks())
        .map(|network| network.addr)
        .collect()
}

#[cfg(test)]
mod tests;
