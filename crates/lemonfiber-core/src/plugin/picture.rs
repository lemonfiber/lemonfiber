//! The picture a service's dashboard entry shows: which one it is, and whether a picture a
//! plugin ships for its own service may be one.
//!
//! A plugin's picture is a stranger's file that every browser in the house opens, so it is
//! judged by its bytes and never by its name: it begins as a PNG does, its header gives a
//! width and a height within [`SIDES`], and it weighs no more than [`MOST_BYTES`]. Nothing
//! past the header is decoded here, which would hand the file to a decoder before anybody
//! asked to see it.

use std::ops::RangeInclusive;
use std::path::Path;

use lemonfiber_manifest::container::{is_picture, PICTURES};
use lemonfiber_plugin::{Manifest, Violation};

use super::first_party::FirstParty;
use crate::ports::filesystem::{Confined, Lying};

use crate::screening::{Raster, RASTER};

/// The picture of a service that has none.
pub(crate) const GENERIC: &str = "generic.png";

/// What the name a plugin's own picture is kept under ends with, after its service's id. No
/// picture of the set ends so and no two services share an id, so it is no other picture's
/// name, and a wiring naming one is read as naming none.
const OWN: &str = ".own.png";

/// The most bytes a picture weighs.
pub(crate) const MOST_BYTES: usize = 128 * 1024;

/// How many pixels wide and high a picture is.
const SIDES: RangeInclusive<u32> = 16..=1024;

/// The media type a picture is, among those a browser is handed.
const MEDIA_TYPE: &str = "image/png";

/// Where a PNG's header begins, after its signature.
const HEADER: usize = 8;

/// The length and the type a PNG's header opens with, which every PNG's first chunk is.
const OPENS: &[u8] = b"\0\0\0\x0dIHDR";

/// Why bytes are no picture the dashboard is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Unfit {
    /// They weigh more than a picture may.
    #[error("is larger than {} KiB", MOST_BYTES / 1024)]
    Heavy,
    /// They do not begin as a PNG does.
    #[error("is not a PNG")]
    NotPng,
    /// The header gives a side outside [`SIDES`].
    #[error("is not from {} to {} pixels wide and high", SIDES.start(), SIDES.end())]
    Sized,
}

/// Whether `bytes` are a picture the dashboard may be given.
///
/// # Errors
///
/// [`Unfit`] saying what keeps them from being one.
pub(crate) fn judged(bytes: &[u8]) -> Result<(), Unfit> {
    if bytes.len() > MOST_BYTES {
        return Err(Unfit::Heavy);
    }
    let sides = RASTER
        .iter()
        .find(|raster| raster.media_type == MEDIA_TYPE)
        .and_then(|raster| sides(*raster, bytes))
        .ok_or(Unfit::NotPng)?;
    if sides.iter().all(|side| SIDES.contains(side)) {
        Ok(())
    } else {
        Err(Unfit::Sized)
    }
}

/// The width and the height the header of `bytes` gives, where they open as `raster` does
/// and then as a PNG's header.
fn sides(raster: Raster, bytes: &[u8]) -> Option<[u32; 2]> {
    let header = (raster.opens)(bytes)
        .then(|| bytes.get(HEADER..))
        .flatten()?
        .strip_prefix(OPENS)?;
    let (wide, rest) = header.split_first_chunk::<4>()?;
    let (high, _) = rest.split_first_chunk::<4>()?;
    Some([u32::from_be_bytes(*wide), u32::from_be_bytes(*high)])
}

/// Every picture the plugin of `manifest` ships in its source at `source`, each as the
/// service it is for and its bytes.
///
/// # Errors
///
/// Each thing under `pictures/` that is no picture of a service it declares, by its path,
/// and that it ships any where `pinned` names it, whose pictures the bundle carries.
pub(crate) fn shipped(
    manifest: &Manifest,
    source: &Path,
    pinned: &[FirstParty],
    confined: &dyn Confined,
) -> Result<Vec<(String, Vec<u8>)>, Vec<Violation>> {
    let refused = |location: String, message: String| Violation { location, message };
    let whole = |message: &str| vec![refused(PICTURES.to_owned(), message.to_owned())];
    let top = source.join(PICTURES);
    match confined.lies(&top, source) {
        Lying::Absent => return Ok(Vec::new()),
        Lying::Escaped => return Err(whole("is reached through a link")),
        Lying::Plain => {}
    }
    if is_pinned(&manifest.plugin.id, pinned) {
        return Err(whole(
            "is shipped by a plugin the bundle pins, whose pictures the bundle carries",
        ));
    }
    let mut entries: Vec<std::fs::DirEntry> =
        std::fs::read_dir(&top)
            .and_then(Iterator::collect)
            .map_err(|why| whole(&format!("is no directory that can be read: {why}")))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut found = Vec::new();
    let mut violations = Vec::new();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let service = manifest
            .services
            .iter()
            .find(|service| name == format!("{}.png", service.id));
        let read = service
            .ok_or_else(|| UNDECLARED.to_owned())
            .and_then(|service| {
                read(&entry, source, confined).map(|bytes| (service.id.clone(), bytes))
            });
        match read {
            Ok(one) => found.push(one),
            Err(why) => violations.push(refused(format!("{PICTURES}/{name}"), why)),
        }
    }
    if violations.is_empty() {
        Ok(found)
    } else {
        Err(violations)
    }
}

/// Why a file under `pictures/` is not one a plugin may ship there.
const UNDECLARED: &str = "is not <service id>.png of a service the plugin declares";

/// Why a picture's file is not read.
const UNREAD: &str = "is not a plain file inside the plugin's source that can be read \
                      through no link";

/// Whether the bundle pins the plugin `id`, by `pinned`.
pub(crate) fn is_pinned(id: &str, pinned: &[FirstParty]) -> bool {
    pinned.iter().any(|one| one.plugin == id)
}

/// The bytes of `entry` in the plugin's source at `source`, judged a picture; or why they
/// are none.
fn read(
    entry: &std::fs::DirEntry,
    source: &Path,
    confined: &dyn Confined,
) -> Result<Vec<u8>, String> {
    let heavy = entry
        .metadata()
        .is_ok_and(|held| held.is_file() && held.len() > MOST_BYTES as u64);
    if heavy {
        return Err(Unfit::Heavy.to_string());
    }
    let bytes = confined
        .bytes(&entry.path(), source)
        .ok()
        .flatten()
        .ok_or_else(|| UNREAD.to_owned())?;
    judged(&bytes)
        .map(|()| bytes)
        .map_err(|unfit| unfit.to_string())
}

/// The name the picture a plugin ships for its own `service` is kept under.
pub(crate) fn own(service: &str) -> String {
    format!("{service}{OWN}")
}

/// The picture the entry of `service` shows, among those `held`: the one its plugin ships
/// for it, else the one its wiring `named`, or its id where it named no picture, else the
/// generic one.
pub(crate) fn chosen(service: &str, named: Option<&str>, held: &dyn Fn(&str) -> bool) -> String {
    let default = format!("{service}.png");
    [
        own(service),
        named
            .filter(|named| is_picture(named) && !named.ends_with(OWN))
            .map_or(default, str::to_owned),
    ]
    .into_iter()
    .find(|name| held(name))
    .unwrap_or_else(|| GENERIC.to_owned())
}

#[cfg(test)]
mod tests;
