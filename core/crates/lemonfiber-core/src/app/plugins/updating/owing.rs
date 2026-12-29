//! What an update holds back of the version it installs and of the one it puts back.

use crate::plugin::{Install, Installed};

use super::super::super::Ctx;
use super::super::proving;

/// Each of `would`'s services held back until the operator gives what it needs, with each
/// proof `install` states that is asked of one of them recorded in `would` as owed, and each
/// mark `was`, the version it replaces, carries on one of them kept in `would`.
pub(super) fn owing(would: &mut Installed, was: &Installed, install: &Install) -> Vec<String> {
    let waiting = proving::held_back(&install.waiting, would);
    would.owed = proving::owed(&install.proofs, &waiting);
    would.marked = was.marks_on(&waiting);
    waiting
}

/// Each of `was`'s services held back beside the stack `manifest` describes and `others`,
/// every plugin installed: each waiting until the operator gives what it needs, and each a
/// proof it still owes is asked of.
pub(super) fn held(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    (was, others): (&Installed, &[Installed]),
) -> Vec<String> {
    [
        proving::held_back(
            &super::super::standing::waiting(ctx, manifest, others, was),
            was,
        ),
        was.owing(),
    ]
    .concat()
}
