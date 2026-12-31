//! What is asked to go: a completed download, a part of the stack, and everything lemonfiber keeps.

use lemonfiber::cli::{RawRemoval, RawRemoving};
use lemonfiber_core::app::{Command, LettingGo, Removing};
use lemonfiber_core::uninstall::Tier;

/// The removal of everything kept, `unseen` being the listing it is agreed to though Docker says
/// nothing: one left empty names none.
pub(crate) fn forgetting(confirm: bool, unseen: Option<String>) -> Command {
    Command::Forget {
        confirm,
        unseen: unseen.filter(|named| !named.trim().is_empty()),
    }
}

/// Which completed download to stop seeding, and the offer being answered.
///
/// A rename and nothing else, which is what makes it worth writing down: the command
/// line calls the answer `--offer`, because what an operator types is the name the run
/// before it printed, and the core calls it the agreement, because what it does with
/// it is compare it against the offer standing now. One word for one thing on each
/// side, and this is the whole of the join.
///
/// Nothing typed is nothing agreed to. A flag given empty is an answer to no offer,
/// and carrying it would be a name the core goes and fails to match, so it is dropped
/// here, where the emptiness is visible, rather than travelling as one.
pub(crate) fn letting(download: String, offer: Option<String>) -> Command {
    Command::StopSeeding(LettingGo {
        download,
        agreement: offer.filter(|named| !named.trim().is_empty()),
    })
}

/// Which removal was asked for, and what was answered about it.
///
/// The four words are a `ValueEnum` on this surface, so a fifth word is refused by
/// the parser before anything here runs — which is why this translation cannot fail
/// and the core's own refusal for an unrecognised removal belongs to the surface that
/// takes one as free text.
///
/// Nothing typed is nothing agreed to, for the reason [`letting`] drops an empty
/// offer: a flag given empty is an answer to no listing, and carrying it would be a
/// name the core goes and fails to match.
pub(crate) fn removing(asked: RawRemoving) -> Command {
    let tier = match asked.tier {
        RawRemoval::Stop => Tier::Stop,
        RawRemoval::Services => Tier::Services,
        RawRemoval::Configuration => Tier::Configuration,
        RawRemoval::Media => Tier::Media,
    };
    let given = |named: &String| !named.trim().is_empty();
    Command::Uninstall(
        Removing::surveying(tier)
            .confirmed(asked.confirm)
            .agreeing(asked.agreed.filter(given))
            .unbacked(asked.without_backup.filter(given))
            .waiting(asked.wait.into()),
    )
}
