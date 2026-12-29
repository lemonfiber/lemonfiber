//! The words that choose for somebody the last restore brought back.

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
    /// Keep out somebody the last restore brought back, before the next start.
    ///
    /// For a restore on a computer that does not know who left since the backup. The next
    /// `lemonfiber up` switches their account off before anybody can sign in.
    KeepOut {
        /// Who, as the restore names them.
        name: String,
        /// The offer being answered, as a run without one printed it.
        #[arg(long)]
        offer: Option<String>,
    },
}
