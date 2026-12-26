//! The picture a service's dashboard entry shows: which one it is, and whether a picture a
//! plugin ships for its own service may be one.
//!
//! A plugin's picture is a stranger's file that every browser in the house opens, so it is
//! judged by its bytes and never by its name: it begins as a PNG does, its header gives a
//! width and a height within [`SIDES`], and it weighs no more than [`MOST_BYTES`]. Nothing
//! past the header is decoded here, which would hand the file to a decoder before anybody
//! asked to see it.

use std::ops::RangeInclusive;

use lemonfiber_manifest::container::is_picture;

use crate::screening::{Raster, RASTER};

/// The picture of a service that has none.
pub(crate) const GENERIC: &str = "generic.png";

/// What the name a plugin's own picture is kept under ends with, after its service's id. No
/// picture of the set holds a second dot, and no two services share an id, so it is no
/// other picture's name.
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
            .filter(|named| is_picture(named))
            .map_or(default, str::to_owned),
    ]
    .into_iter()
    .find(|name| held(name))
    .unwrap_or_else(|| GENERIC.to_owned())
}

#[cfg(test)]
mod tests;
