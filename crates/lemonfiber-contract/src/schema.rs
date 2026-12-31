//! The keywords the contract's schemas are walked by, and how a walk follows a reference.

use serde_json::Value;

/// The keyword a schema names another it stands for under.
pub(crate) const REFERENCE: &str = "$ref";

/// The keyword a schema lists the schemas of an object's named members under.
pub(crate) const PROPERTIES: &str = "properties";

/// The keyword a schema gives the schema of each entry of an array under.
pub(crate) const ITEMS: &str = "items";

/// What each value a schema names no property for is held to.
pub(crate) const OTHERS: &str = "additionalProperties";

/// The keyword a schema lists schemas a value matches every one of under.
pub(crate) const ALL_OF: &str = "allOf";

/// The keyword a schema lists schemas a value matches at least one of under.
pub(crate) const ANY_OF: &str = "anyOf";

/// The keyword a schema lists schemas a value matches exactly one of under.
pub(crate) const ONE_OF: &str = "oneOf";

/// The keyword a schema names the type of a value under.
pub(crate) const TYPE: &str = "type";

/// The type of a value written as text.
pub(crate) const TEXT: &str = "string";

/// The type of a value written as a whole number.
pub(crate) const INTEGER: &str = "integer";

/// How many references a walk follows at one place.
const REFERRED_MOST: usize = 32;

/// The schema of `root` that `reference` points to, where it is one of the root's and
/// fewer than [`REFERRED_MOST`] were followed to reach it.
pub(crate) fn referred<'s>(root: &'s Value, reference: &str, followed: usize) -> Option<&'s Value> {
    (followed < REFERRED_MOST)
        .then(|| reference.strip_prefix('#'))
        .flatten()
        .and_then(|pointer| root.pointer(pointer))
}
