//! What an update holds back of the version it installs and of the one it puts back.

use crate::plugin::{Install, Installed};

use super::super::super::Ctx;
use super::super::proving;

/// Each of `would`'s services held back until the operator gives what it needs, with each
/// proof `install` states that is asked of one of them recorded in `would` as owed.
pub(super) fn owing(would: &mut Installed, install: &Install) -> Vec<String> {
    let waiting = proving::held_back(&install.waiting, would);
    would.owed = proving::owed(&install.proofs, &waiting);
    waiting
}

/// Each of `was`'s services held back beside the stack `manifest` describes and every
/// other plugin installed: each waiting until the operator gives what it needs, and each a
/// proof it still owes is asked of.
pub(super) fn held(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    was: &Installed,
) -> Vec<String> {
    let others = super::super::read(ctx)
        .map_or_else(|_| Vec::new(), |register| register.installed().to_vec());
    [
        proving::held_back(
            &super::super::standing::waiting(ctx, manifest, &others, was),
            was,
        ),
        was.owing(),
    ]
    .concat()
}
