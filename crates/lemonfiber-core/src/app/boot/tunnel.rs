//! Whether the tunnel came back with the stack.

use crate::app::Ctx;
use crate::doctor::{Category, Narrowing, Verdict};
use crate::model::BootTunnel;

/// What the trust checks found of the tunnel after the stack came back.
///
/// Narrowed to the tunnel, because that is the part of a restart that does not look
/// after itself: containers come back under their own restart policies, and a tunnel
/// comes back with a new address and, commonly, a different forwarded port. An
/// unreadable stack leaves this unchecked rather than wrong — a diagnosis that could
/// not run has established nothing, and reporting that as a failed boot would be the
/// comfortable falsehood — and held needs a check of it that passed.
pub(super) async fn found(ctx: &Ctx) -> BootTunnel {
    crate::app::engine::diagnose(ctx, &Narrowing::Category(Category::Vpn), false)
        .await
        .map_or(BootTunnel::NotChecked, |report| {
            established(&report.findings)
        })
}

/// What `findings` of the tunnel come to: not established where one failed or warned,
/// held where one passed, and otherwise not checked.
pub(super) fn established(findings: &[crate::doctor::Finding]) -> BootTunnel {
    let named: Vec<&str> = findings
        .iter()
        .filter(|finding| matches!(finding.verdict, Verdict::Fail(_) | Verdict::Warn(_)))
        .map(|finding| finding.check.as_str())
        .collect();
    if !named.is_empty() {
        return BootTunnel::NotEstablished {
            said: format!(
                "the stack came back and its tunnel did not: {}",
                named.join(", ")
            ),
        };
    }
    if findings
        .iter()
        .any(|finding| matches!(finding.verdict, Verdict::Pass { .. }))
    {
        BootTunnel::Held
    } else {
        BootTunnel::NotChecked
    }
}
