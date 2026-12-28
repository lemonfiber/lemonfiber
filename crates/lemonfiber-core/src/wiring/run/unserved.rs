//! The refusal of a media server that would leave media the household is served now with
//! nothing to serve them.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::{Bind, Manifest};

use super::bringing::{brought, carried};
use crate::app::Ctx;
use crate::door::SHELF_MEDIA;
use crate::error::codes::wire::MEDIA_UNSERVED;
use crate::error::{Problem, Remedy};
use crate::plugin::Installed;
use crate::wiring::substituting::name;

/// Why `service` may not fill `media.serve` in the place of `filler`: `media`, which `filler`
/// serves, would be served to the household by nothing. Names what this build carries that
/// would serve them beside `service`, where one does.
pub(super) fn problem(
    ctx: &Ctx,
    (manifest, installed): (&Manifest, &[Installed]),
    (service, filler): (&str, &str),
    media: &[String],
) -> Problem {
    let (chosen, now) = (
        name(manifest, installed, service),
        name(manifest, installed, filler),
    );
    let left = said(media);
    let beside = carried(installed, &|part| {
        let serves = |id: &str| {
            part.services
                .iter()
                .find(|one| one.id == id)
                .is_some_and(|one| one.bind == Some(Bind::Lan))
        };
        part.services
            .iter()
            .filter(|one| one.provides.iter().any(|named| named == serve::CAPABILITY))
            .filter(|one| shelved(&one.media_types))
            .filter(|one| serves(one.fronts.as_deref().unwrap_or(&one.id)))
            .any(|one| media.iter().all(|medium| one.media_types.contains(medium)))
    });
    let other = Remedy::new(format!("Choose a media server that serves {left} as well"))
        .with_detail("lemonfiber wiring");
    let remedy = brought(ctx, manifest, &beside).map_or(other, |part| part.remedy());
    Problem::new(
        MEDIA_UNSERVED,
        format!("choosing {chosen} would leave {left} with nothing to serve them"),
        format!(
            "Nothing was changed. {now} serves {left} now. The guarded door and what plays from \
             this stack follow this choice, and nothing else the household reaches serves them. \
             A media server that serves none of what is watched runs beside the one chosen, and \
             needs no choice."
        ),
        remedy,
    )
}

/// Whether `media` holds nothing that is watched.
fn shelved(media: &[String]) -> bool {
    media
        .iter()
        .all(|medium| SHELF_MEDIA.contains(&medium.as_str()))
}

/// `media` in the household's words.
fn said(media: &[String]) -> String {
    let words: Vec<&str> = media
        .iter()
        .map(|medium| match medium.as_str() {
            "movies" => "films",
            "tv" => "series",
            other => other,
        })
        .collect();
    match words.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        words => words.concat(),
    }
}

#[cfg(test)]
mod tests;
