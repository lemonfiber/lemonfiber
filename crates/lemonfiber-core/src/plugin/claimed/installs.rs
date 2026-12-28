//! Whether what a plugin's source came to would be installed.

use super::{Asserted, Claiming, Shown, Verdict};

/// Whether what was read would be installed.
///
/// A refusal is the manifest contradicting what this build publishes, a refuted claim is
/// a service that does not do what it says, and a proof its own recording refuses is the
/// plugin failing its own condition for being installed at all — all three stop an
/// install. An unproven one does not, in any of the three: nothing has been established
/// about the service, so the capability goes unfilled and the plugin is installed
/// without filling it, which is a different fact from the service being broken.
///
/// A contributed check is not here. It reports on a running stack rather than gating
/// one, so a check its recording refuses is a check finding the thing it exists to
/// find.
pub(super) fn installs(
    refusals: &[lemonfiber_plugin::Violation],
    capabilities: &[Claiming],
    proofs: &[Asserted],
) -> bool {
    refusals.is_empty()
        && !capabilities
            .iter()
            .any(|claiming| claiming.shown == Shown::Refuted)
        && !proofs
            .iter()
            .any(|proof| matches!(proof.verdict, Verdict::Failed { .. }))
}
