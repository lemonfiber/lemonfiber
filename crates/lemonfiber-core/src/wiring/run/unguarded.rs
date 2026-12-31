//! A choice that changes the rules a stream guard enforces while several could be it and none
//! is chosen, so none would be told.

use lemonfiber_contract::capabilities::{identity::source, media::serve};
use lemonfiber_manifest::Manifest;

use crate::app::keeping_out;
use crate::app::Ctx;
use crate::error::codes::wire::UNGUARDED;
use crate::error::{Problem, Remedy};

/// Refuse a choice for `capability` that moves what the household watches from or signs in
/// through, where several services could be the stream guard and none is chosen.
///
/// # Errors
///
/// That refusal, naming each guard and the command that chooses one.
pub(super) fn refused(
    ctx: &Ctx,
    manifest: &Manifest,
    capability: &str,
) -> Result<(), Box<Problem>> {
    if ![serve::CAPABILITY, source::CAPABILITY].contains(&capability) {
        return Ok(());
    }
    let fillers = crate::app::targets::managed_fillers(ctx, manifest, None);
    let Some((why, choosing)) =
        keeping_out::undecided(&fillers).zip(keeping_out::choosing(&fillers))
    else {
        return Ok(());
    };
    Err(Box::new(Problem::new(
        UNGUARDED,
        why,
        format!(
            "Nothing was changed. Another service for {capability} changes what a stream guard \
             enforces, and each of these would go on enforcing what it was last handed."
        ),
        Remedy::new("Choose which one guards the media server's streams, then choose this again")
            .with_detail(choosing),
    )))
}
