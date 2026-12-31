//! Asking the stack's own checks what they make of the machine, twice.
//!
//! **What a plugin's own proofs cannot see is the whole reason this runs.** A proof
//! asks the plugin's service whether it does what the plugin said it does. It has no
//! way to notice that the container took a port another service was listening on, or
//! that the disk the library sits on no longer has room, or that the tunnel stopped
//! carrying what it was carrying — and those are the things an operator finds out
//! about days later. The stack's own diagnosis notices all three and is already
//! written.
//!
//! **Read twice and compared, never read once and judged.** A machine with a failing
//! indexer key is a machine that fails a diagnosis, and an install refused on those
//! grounds would be refused for something it did not do and cannot fix. So the first
//! reading is taken before anything is written and is the thing the second is held
//! against; [`crate::plugin::against`] is the rule, and lives with the vocabulary
//! because every case of it can be decided without a machine.
//!
//! **Neither reading is disruptive.** Proving an install is no reason to drop the
//! default route or spend a live indexer search, twice — which is the same care a
//! repair takes when it proves its own work, for the same reason.

use crate::doctor::{locked_out, Check, Finding, Narrowing, Verdict};
use crate::error::Problem;
use crate::patience::Patience;
use crate::plugin::{against, brought, Installed, Verification};

use super::super::engine::Stack;
use super::super::Ctx;

/// The first reading, and the one thing in this that can refuse.
///
/// Answers with the manifest as well as the findings, because the second reading is
/// built from the same document: what can be read has been read by then, and a second
/// read that could fail where the first did not would be a refusal arriving after the
/// machine had already been written to.
///
/// # Errors
///
/// Where the stack's own manifest cannot be read, which is the one thing every check
/// needs before any of them can run. Its one caller asks it before a byte of the
/// install is written, so a refusal here leaves nothing to put back.
pub(crate) async fn looked(ctx: &Ctx) -> Result<(Stack, Vec<Finding>), Box<Problem>> {
    let (stack, checks) = super::super::engine::assembled(ctx, false).await?;
    let findings = examined(ctx, &stack, &checks).await;
    Ok((stack, findings))
}

/// The second reading, over checks built afresh from the manifest the first read.
///
/// Fresh instances rather than the first reading's, and that is the point of asking
/// again: a check holds what it read when it was built, so putting the same instances
/// a second question would compare the install against the very reading it was meant
/// to change — and would report every install as having broken nothing.
async fn again(ctx: &Ctx, stack: &Stack) -> Vec<Finding> {
    let checks = super::super::engine::assembling(ctx, stack, false);
    examined(ctx, stack, &checks).await
}

/// What the stack's own checks make of `would` once its proofs held: the reading taken
/// before it, `before`, against one taken again now.
///
/// The decline service looks at the media server every so often, so right after `would`
/// stopped that server it may still say what it saw then. Where that is all that got worse,
/// it is asked again until it has looked since, within a start's patience.
pub(super) async fn verified(
    ctx: &Ctx,
    (stack, before): (&Stack, &[Finding]),
    would: &Installed,
) -> Verification {
    let own = brought(would);
    let own: Vec<&str> = own.iter().map(String::as_str).collect();
    let mut after = again(ctx, stack).await;
    let checked = against(before, &after, &own);
    let is_unlooked = |one: &Finding| one.check == locked_out::CHECK;
    if checked.held() || !checked.broke.iter().all(|broke| is_unlooked(&broke.now)) {
        return checked;
    }
    let looked = Patience::within(ctx.patience)
        .until(
            || locks(ctx, stack),
            |found| found.iter().filter(|one| is_unlooked(one)).all(is_fine),
        )
        .await;
    after.retain(|one| !one.check.starts_with(locked_out::CHECK));
    after.extend(looked);
    against(before, &after, &own)
}

/// What the check of locked accounts alone finds now.
async fn locks(ctx: &Ctx, stack: &Stack) -> Vec<Finding> {
    let check: Box<dyn Check> = Box::new(super::super::engine::locked_out(ctx, &stack.manifest));
    examined(ctx, stack, &[check]).await
}

/// Whether `finding` raises nothing and says so.
const fn is_fine(finding: &Finding) -> bool {
    matches!(
        finding.verdict,
        Verdict::Pass { .. } | Verdict::Skipped { .. }
    )
}

/// One reading, through the pairing every other caller's goes through.
///
/// Through [`crate::app::engine::examined`] rather than the bare runner, so a warning
/// the operator has already answered for is marked as answered on both sides. A
/// reading that skipped that would have a settled question read as freshly wrong on
/// one side of the comparison and not the other, which is a difference the install
/// would be blamed for.
async fn examined(
    ctx: &Ctx,
    stack: &Stack,
    checks: &[Box<dyn crate::doctor::Check>],
) -> Vec<Finding> {
    super::super::engine::examined(ctx, &stack.manifest.services, checks, &Narrowing::Suite)
        .await
        .findings
}

#[cfg(test)]
mod tests;
