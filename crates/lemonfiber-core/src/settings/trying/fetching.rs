//! What trying a login downloads first, said with its size before any of it is.

use crate::app::Ctx;
use crate::ports::registry::Image;

/// What this machine downloads before it can try a login in the guard's `image`: each image it
/// holds none of, with its size; nothing where it holds them all, or may fetch none.
pub(super) async fn said(ctx: &Ctx, image: &str) -> Option<String> {
    ctx.fetching()?;
    let mut fetched = Vec::new();
    for reference in [Some(image), lemonfiber_bundled::FENCE]
        .into_iter()
        .flatten()
    {
        if matches!(ctx.seams.images.identified(reference).await, Ok(None)) {
            fetched.push(sized(ctx, reference).await);
        }
    }
    (!fetched.is_empty()).then(|| {
        format!(
            "To try the login, this machine downloads {} first.",
            fetched.join(" and ")
        )
    })
}

/// `reference` by the name it is known by, with the size of what a machine downloads for it.
async fn sized(ctx: &Ctx, reference: &str) -> String {
    let (named, digest) = reference.split_once('@').unwrap_or((reference, ""));
    let repository = named
        .rsplit_once(':')
        .filter(|(_, tag)| !tag.contains('/'))
        .map_or(named, |(repository, _)| repository);
    match ctx
        .seams
        .registry
        .weighs(&Image::new(repository, digest))
        .await
    {
        Ok(bytes) => format!("{named} ({})", lemonfiber_words::bytes::decimal(bytes)),
        Err(why) => format!("{named} (its size is not known: {})", why.reason),
    }
}

#[cfg(test)]
mod tests;
