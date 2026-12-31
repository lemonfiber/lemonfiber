//! The values a surface renders.
//!
//! One set of types, serialised directly. `--json` and the web API are the same
//! values rather than two hand-maintained projections of them, which is what
//! makes the web API and the TUI's interface the same thing by construction —
//! and gives the machine-readable contract exactly one thing to version.

/// The machine-readable output contract's version.
///
/// Additive change leaves it alone, so a script asserting `== 1` keeps working
/// as features are added. Removing or retyping a field increments it.
pub const API_VERSION: u32 = 1;

mod administrator_reset;
mod after_restore;
mod alerts;
mod announce;
mod asking;
mod automations;
mod booted;
mod catalogue;
mod checking;
mod cleanup;
mod crossseed;
mod door;
mod entry;
mod envelope;
mod first;
mod handoff;
mod healing;
mod held;
mod history;
mod hosting;
mod household;
mod household_restored;
mod invitation;
pub mod kind;
mod metrics;
mod migration;
mod notifying;
mod octets;
mod offered;
mod playback;
mod playing;
mod provenance;
mod quality;
mod queue;
mod ran;
mod running;
mod screening;
mod self_update;
mod settings;
mod settled;
mod since_restore;
mod stores;
mod subtitles;
mod trace;
mod underneath;
mod undone;
mod unsettled;
mod upgrade;
mod walkthrough;
mod watcher;
mod wiring;
mod wishing;

pub use administrator_reset::*;
pub use after_restore::*;
pub use alerts::*;
pub use announce::*;
pub use asking::*;
pub use automations::*;
pub use booted::*;
pub use catalogue::*;
pub use checking::*;
pub use cleanup::*;
pub use crossseed::*;
pub use door::*;
pub use entry::*;
pub use envelope::*;
pub use first::*;
pub use handoff::*;
pub use healing::*;
pub use held::*;
pub use history::*;
pub use hosting::*;
pub use household::*;
pub use household_restored::*;
pub use invitation::*;
pub use metrics::*;
pub use migration::*;
pub use notifying::*;
pub use octets::*;
pub use offered::*;
pub use playback::*;
pub use playing::*;
pub use provenance::*;
pub use quality::*;
pub use queue::*;
pub use ran::*;
pub use running::*;
pub use screening::*;
pub use self_update::*;
pub use settings::*;
pub use settled::*;
pub use since_restore::*;
pub use stores::*;
pub use subtitles::*;
pub use trace::*;
pub use underneath::*;
pub use undone::*;
pub use unsettled::*;
pub use upgrade::*;
pub use walkthrough::*;
pub use watcher::*;
pub use wiring::*;
pub use wishing::*;

#[cfg(test)]
mod tests;
