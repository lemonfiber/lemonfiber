//! Whose a journalled change is, where the answer is a plugin.
//!
//! Removing or updating a plugin puts back every change that is the plugin's, so the
//! question decides what leaves the machine with it. It is answered from what the
//! entry itself carries, the operation it was journalled under, and from nothing a
//! plugin's author chose beyond its id.

use crate::journal::Change;

/// Whose a plugin's changes are: the operation every change it makes is journalled under.
///
/// Not the bare id. An id is a stranger's choice from the same letters lemonfiber's own
/// operations are named in, and removing a plugin puts back every change journalled
/// under its operation — so a plugin called after one of them would take that
/// operation's changes back with it. The word in front is one no operation of
/// lemonfiber's own begins with.
#[must_use]
pub fn owner(plugin: &str) -> String {
    format!("{OWNER}{plugin}")
}

/// The word in front of a plugin's id that makes the operation its changes are
/// journalled under.
const OWNER: &str = "plugin ";

/// The plugin an operation is the owner of, where it is a plugin's.
#[must_use]
pub fn owned_by(operation: &str) -> Option<&str> {
    operation.strip_prefix(OWNER)
}

/// Whether `change` is one of the plugin's own: one journalled under [`owner`].
#[must_use]
pub fn owns(plugin: &str, change: &Change) -> bool {
    change.operation == owner(plugin)
}

#[cfg(test)]
mod tests;
