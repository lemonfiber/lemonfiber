//! The actions about how the media is held that carry a preset, a media type or the one
//! item a subtitle fetch is for.

/// The action whose command carries the quality it was given.
///
/// Choosing is the only one of the three quality actions that takes a preset or a
/// media type. Re-asserting the recorded choice re-asserts what is recorded, and
/// upgrading re-fetches at what is recorded — neither takes a new choice, and the
/// command line declares neither argument on them.
///
/// `quality-upgrade` is where dropping one costs the most. A caller that named a
/// preset and a media type asked to upgrade one kind of media to one quality; the
/// command re-fetches the whole library at the quality already recorded, which is
/// a far larger download than the one the agreement beside it was given for.
pub const TAKES_PRESET: &[&str] = &["quality-set"];

/// The actions whose command carries a media type: the one a quality choice applies to,
/// and the one the item a subtitle fetch is for is filed as.
pub const TAKES_MEDIA_TYPE: &[&str] = &["quality-set", "subtitles-fetch"];

/// The action whose command carries the curator's own id for the one item it fetches
/// subtitles for.
pub const TAKES_ITEM_ID: &[&str] = &["subtitles-fetch"];
