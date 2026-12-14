//! The reads of the automations a stack runs beside its services: each one with its
//! proof, and cross-seeding and announce-driven grabbing each read whole.

use lemonfiber_core::app::{AnnounceAction, Automating, Command, CrossSeedAction};

/// Each automation the stack runs beside its services, with whether it works.
pub const AUTOMATIONS: &str = "/api/automations";

/// Cross-seeding: where it stands, the last pass, what it matched, whether the torrent client
/// takes its credential, and the proof of its wiring.
pub const CROSS_SEED: &str = "/api/cross-seed";

/// Announce-driven grabbing: where it stands, each channel, each filter, each match held,
/// the lines left unparsed, and the proof of its wiring.
pub const ANNOUNCE: &str = "/api/announce";

/// What `read`, one of this module's reads, asks for.
pub(super) fn asked(read: &str) -> Command {
    Command::Automations(match read {
        CROSS_SEED => Automating::CrossSeed(CrossSeedAction::Show),
        ANNOUNCE => Automating::Announce(AnnounceAction::Show),
        _ => Automating::List,
    })
}
