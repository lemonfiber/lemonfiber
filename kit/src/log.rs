//! What a server's activity log holds of accounts since a moment, read whole. A server
//! gives its log a page at a time, newest first, and says nothing of what it left out.

use std::collections::BTreeSet;

use lemonfiber_ports::service::Failure;
use lemonfiber_ports::Instant;

use crate::client::{Dialect, Server};
use crate::recounting::{read_page, Activity};

/// Where a server gives its activity log, whoever its entries name.
const ENTRIES: &str = "/System/ActivityLog/Entries";

/// How many entries are asked for at a time.
const PAGE: usize = 100;

/// Why a log is not read whole from a server that gives one part of it again and again.
const SAME_AGAIN: &str = "the media server gave the same part of what it recorded twice";

/// The entries of a log since a moment, newest first, and whether the log reaches back to
/// before it.
pub struct Since {
    /// Whether the log still holds an entry from before that moment. Where it holds none,
    /// it may have let go of some that came after it.
    pub reaches_back: bool,
    /// Every entry it holds from that moment on, and each one that names no moment.
    pub entries: Vec<Activity>,
}

/// Every entry `server`'s activity log holds from `since` on.
///
/// # Errors
///
/// Where the server cannot be asked or any page of its log read.
pub async fn since<D: Dialect>(server: &Server<D>, since: Instant) -> Result<Since, Failure> {
    let mut met = BTreeSet::new();
    let mut entries = Vec::new();
    let mut start = 0;
    loop {
        let path = format!("{ENTRIES}?StartIndex={start}&Limit={PAGE}");
        let page: Vec<Activity> = read_page(
            server,
            &path,
            "what the media server recorded could not be read",
        )
        .await?;
        if page.is_empty() {
            return Ok(Since {
                reaches_back: false,
                entries,
            });
        }
        start += page.len();
        let known = met.len();
        for entry in page {
            if entry.at().is_some_and(|at| at < since) {
                return Ok(Since {
                    reaches_back: true,
                    entries,
                });
            }
            if met.insert(entry.id()) {
                entries.push(entry);
            }
        }
        if met.len() == known {
            return Err(server.endpoint().refused(SAME_AGAIN));
        }
    }
}

#[cfg(test)]
mod tests;
