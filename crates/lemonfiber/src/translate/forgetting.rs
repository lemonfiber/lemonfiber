//! Everything lemonfiber keeps, asked to go.

use lemonfiber_core::app::Command;

/// The removal of everything kept, `unseen` being the listing it is agreed to though Docker says
/// nothing: one left empty names none.
pub(crate) fn forgetting(confirm: bool, unseen: Option<String>) -> Command {
    Command::Forget {
        confirm,
        unseen: unseen.filter(|named| !named.trim().is_empty()),
    }
}
