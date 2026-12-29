//! A member's flag of a subtitle placed for a title on their own shelf.
//!
//! The title is read through the member's own shelf, so a title they may not see is
//! answered as absent. The subtitle finder's item is found by the catalogue reference the
//! media server answers for it, never by its title, and the member is answered only
//! whether another subtitle is being looked for.

use super::{an_item, failed, member, not_an_item, refused, server, Ctx};
use crate::error::codes::play::{NOT_A_LANGUAGE, NOT_ON_THEIR_SHELF, UNFLAGGED};
use crate::error::Problem;
use crate::model::SubtitleFlagReport;
use crate::ports::media::Kind;
use crate::ports::service::{is_language, language_code, Item, Medium};
use crate::seed::run::{flag_subtitle, Referenced};

/// Flag the subtitle placed in `language` for the title `id` on the shelf of the member
/// `named`.
///
/// # Errors
///
/// A [`Problem`] where the id names nothing the server could hold, where `language` is
/// neither an ISO 639-1 code nor the name of one of the household's subtitle languages,
/// where the member or the title on their shelf is not found, and where the subtitle
/// cannot be flagged, naming no reason to the member.
pub(super) async fn flagged(
    ctx: &Ctx,
    named: &str,
    id: &str,
    language: &str,
) -> Result<SubtitleFlagReport, Box<Problem>> {
    if !an_item(id) {
        return Err(not_an_item());
    }
    let code =
        spoken(ctx, language).ok_or_else(|| refused(NOT_A_LANGUAGE, "That is not a language"))?;
    let server = server(ctx).await?;
    let member = member(server.identity.as_ref(), named).await?;
    let title = server
        .serve
        .title(Some(member.id.as_str()), id)
        .await
        .map_err(|failure| failed(&failure))?
        .ok_or_else(|| refused(NOT_ON_THEIR_SHELF, "That title is not on this shelf"))?;
    let unflagged = || refused(UNFLAGGED, "That subtitle was not flagged");
    let referenced = referenced(&title.item).ok_or_else(unflagged)?;
    let flagged = flag_subtitle(ctx, referenced, &code)
        .await
        .map_err(|_| unflagged())?;
    Ok(SubtitleFlagReport {
        id: id.to_owned(),
        language: language.to_owned(),
        flagged,
        rehearsed: ctx.dry_run,
    })
}

/// The ISO 639-1 code `language` names: itself where it is one, and otherwise the code of
/// the household's subtitle language named so; none for anything else.
fn spoken(ctx: &Ctx, language: &str) -> Option<String> {
    if is_language(language) {
        return Some(language.to_owned());
    }
    let code = language_code(language)?;
    crate::settings::subtitle_languages(ctx)
        .codes
        .into_iter()
        .find(|held| held == code)
}

/// The curator's catalogue reference for `item`: a film by its `TMDB` id, an episode by its
/// series' `TheTVDB` id with its season and number; none for anything else and where the
/// media server does not answer one.
fn referenced(item: &Item) -> Option<Referenced> {
    let reference = item.reference?;
    match item.medium {
        Medium::Film => Some(Referenced {
            which: Kind::Movies,
            reference,
            episode: None,
        }),
        Medium::Episode => Some(Referenced {
            which: Kind::Tv,
            reference,
            episode: Some(item.episode?),
        }),
        Medium::Series | Medium::Other => None,
    }
}

#[cfg(test)]
mod tests;
