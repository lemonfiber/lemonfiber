//! Whether every credential and every setting lemonfiber holds is kept where it reads it.

use lemonfiber_manifest::Manifest;

use super::Check;
use crate::app::Ctx;

mod passed_over;
mod sharing;
mod unfiled;

/// Whether a credential is still in the environment file, whether two services' would be kept
/// under one name, and whether a setting in that file is not in force.
pub(crate) fn checked(ctx: &Ctx, manifest: &Manifest) -> [Box<dyn Check>; 3] {
    [
        Box::new(unfiled::UnfiledCheck::new(ctx.clone())),
        Box::new(sharing::SharingCheck::of(
            &crate::app::targets::fillers_here(ctx, manifest),
        )),
        Box::new(passed_over::PassedOverCheck::new(ctx.clone())),
    ]
}
