//! Whether every credential lemonfiber holds is kept where it reads it.

use lemonfiber_manifest::Manifest;

use super::Check;
use crate::app::Ctx;

mod sharing;
mod unfiled;

/// Whether a credential is still in the environment file, whether two services' would be kept
/// under one name, and whether a key was left at a media server nobody uses it at.
pub(crate) fn checked(ctx: &Ctx, manifest: &Manifest) -> [Box<dyn Check>; 3] {
    [
        Box::new(super::key_left::KeyLeftCheck::new(
            ctx.clone(),
            manifest.clone(),
        )),
        Box::new(unfiled::UnfiledCheck::new(ctx.clone())),
        Box::new(sharing::SharingCheck::of(
            &crate::app::targets::fillers_here(ctx, manifest),
        )),
    ]
}
