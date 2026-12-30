//! The actions about watching that carry a device, a position, an id, a live stream, a
//! pass or the code another device shows.

/// The actions whose command carries the id a player keeps for the device it plays on.
///
/// A grant, a browser's play and a channel tuned for a browser: the device is what the
/// session each opens belongs to, so asking again for the same one replaces that session
/// rather than adding another.
pub const TAKES_DEVICE: &[&str] = &["grant", "play", "tune"];

/// The action whose command carries how far a member got through one title: the
/// position and whether they finished it, which are one report.
pub const TAKES_PROGRESS: &[&str] = &["watched"];

/// The actions whose command carries one thing by its id: a title, a channel, a wake a
/// phone confirms, an announce filter, or a cleanup plan the operator applies.
pub const TAKES_TITLE: &[&str] = &[
    "cleanup-apply",
    "announce-filter-save",
    "announce-filter-switch",
    "announce-filter-remove",
    "watched",
    "ask",
    "push-woken",
    "tune",
    "play",
    "subtitle-flag",
];

/// The action whose command carries the language of a subtitle a member flags as wrong.
pub const TAKES_LANGUAGE: &[&str] = &["subtitle-flag"];

/// The action whose command carries a live stream the core opened, to renew or to close.
pub const TAKES_STREAM: &[&str] = &["tune"];

/// The action whose command carries a pass a browser hands back for a new one.
pub const TAKES_PASS: &[&str] = &["play"];

/// The action whose command carries the code another device's own app shows.
pub const TAKES_CODE: &[&str] = &["device-approve"];
