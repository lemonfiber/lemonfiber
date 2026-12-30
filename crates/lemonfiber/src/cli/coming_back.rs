//! The words that choose for the people the last restore brought back.

use clap::Subcommand;

/// What is chosen, and for whom.
#[derive(Debug, Subcommand)]
pub enum ComesBackCommand {
    /// Keep out somebody the last restore brought back, before the media server starts.
    ///
    /// For a restore that waits for a yes to who comes back. Their account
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
    /// For a restore on a computer that does not know who left since the backup, or whose media
    /// server's plugin cannot tell who has a password: the media server stays stopped until then.
    /// Whoever comes back switched off is named too. Keep out first whoever is not to come back, then answer
    /// the offer this prints with the names. Nothing starts: `lemonfiber up` goes on.
    Agree {
        /// The offer being answered, as a run without one printed it.
        #[arg(long)]
        offer: Option<String>,
    },
}
