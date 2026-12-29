//! The JSON endpoints lemonfiber answers on loopback.
//!
//! Every endpoint answers with the envelope the equivalent command emits under
//! `--json`, byte for byte. A script piping one and a browser fetching the other
//! receive the same document, so this surface adds no vocabulary of its own and
//! cannot drift from the command line by having its own opinion.
//!
//! What it does add is refusal. A writable API on loopback is reachable from any
//! page the operator visits, which the command line never was, so what a request
//! must carry to be answered is stated here rather than assumed.

pub mod actions;
pub mod admission;
pub mod capabilities;
pub mod contract;
pub mod device_keys;
pub mod entitled;
pub mod events;
mod faulted;
mod following;
pub mod frontend;
pub mod guard;
pub mod jobs;
pub mod keys;
pub mod listener;
pub mod metrics_query;
pub mod notify_events;
pub mod push_endpoints;
pub mod read;
pub mod refusal;
pub mod revoking;
pub mod router;
pub mod routing;
pub mod serve;
pub mod setup;
pub mod spoken;
mod standing;
mod tailing;
