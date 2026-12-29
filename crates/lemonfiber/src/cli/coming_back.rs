//! The words that choose for the people the last restore brought back.

use clap::Subcommand;

/// What is chosen, and for whom.
#[derive(Debug, Subcommand)]
pub enum ComesBackCommand {
    /// Let somebody back in whom the last restore could not keep out.
    ///
    /// Their account stays as the backup holds it, so the password they had then opens it
    /// again. Refused where it opens without one. Nothing starts: `lemonfiber up` goes on.
    LetIn {
        /// Who, as the restore names them.
        name: String,
        /// The offer being answered, as a run without one printed it.
        #[arg(long)]
        offer: Option<String>,
    },
    /// Keep out somebody the last restore brought back, before the media server starts.
    ///
    /// For a restore on a computer that does not know who left since the backup. Their account
    /// is switched off before anybody can sign in.
    KeepOut {
        /// Who, as the restore names them.
        name: String,
        /// The offer being answered, as a run without one printed it.
        #[arg(long)]
        offer: Option<String>,
    },
    /// Say yes to everybody the last restore brings back.
    ///
    /// For a restore on a computer that does not know who left since the backup: the media
    /// server stays stopped until then. Keep out first whoever is not to come back, then answer
    /// the offer this prints with the names. Nothing starts: `lemonfiber up` goes on.
    Agree {
        /// The offer being answered, as a run without one printed it.
        #[arg(long)]
        offer: Option<String>,
    },
}
