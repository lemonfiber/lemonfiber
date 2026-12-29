//! Whether the library holds something yet, and asking the server to scan it again.

use lemonfiber_ports::http::Method;
use lemonfiber_ports::media::{Kind, TitleKind};
use lemonfiber_ports::service::Failure;
use serde::Deserialize;

use crate::client::{item_type, Dialect, Server};

#[derive(Deserialize)]
struct ItemPage {
    #[serde(rename = "Items", default)]
    items: Vec<LibraryItem>,
}

#[derive(Deserialize)]
struct LibraryItem {
    #[serde(rename = "Name", default)]
    name: String,
}

const fn held_types(kind: TitleKind) -> Option<&'static str> {
    match kind {
        TitleKind::Tv => Some(item_type(Kind::Tv)),
        TitleKind::Movies => Some(item_type(Kind::Movies)),
        TitleKind::Music => Some("MusicAlbum,MusicArtist"),
        TitleKind::Books => Some("Book,AudioBook"),
        TitleKind::Audiobooks => Some("AudioBook"),
        TitleKind::Comics | TitleKind::Podcasts => None,
    }
}

/// Whether `server`'s library holds an item of `kind` whose name holds `term`, whatever
/// its case; never for a kind the server files nothing under.
///
/// # Errors
///
/// Where the server cannot be asked or its answer read.
pub async fn has_item<D: Dialect>(
    server: &Server<D>,
    kind: TitleKind,
    term: &str,
) -> Result<bool, Failure> {
    let Some(types) = held_types(kind) else {
        return Ok(false);
    };
    let path = format!("/Items?Recursive=true&IncludeItemTypes={types}");
    let response = server.as_admin(Method::Get, &path, None).await?;
    let page: ItemPage = server
        .endpoint()
        .decode(&response, "the library could not be read")?;
    let needle = term.to_lowercase();
    Ok(page
        .items
        .iter()
        .any(|item| item.name.to_lowercase().contains(&needle)))
}

/// Ask `server` to scan its libraries again.
///
/// # Errors
///
/// Where the server cannot be asked or refuses.
pub async fn rescan<D: Dialect>(server: &Server<D>) -> Result<(), Failure> {
    let response = server
        .as_admin(Method::Post, "/Library/Refresh", None)
        .await?;
    server.endpoint().expect_success(&response)
}

#[cfg(test)]
mod tests;
