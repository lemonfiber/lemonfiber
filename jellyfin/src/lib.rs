//! lemonfiber's adapter for Jellyfin: the `media.serve` and `identity.source` contracts,
//! spoken in front of one Jellyfin server and translated to its own API.

pub mod adapter;
pub use adapter_kit_jellyfin::credential;
pub mod jellyfin;
mod shape;
