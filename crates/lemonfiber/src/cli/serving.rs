//! What serving the surface or the pass service is asked for, and what a question about
//! the surface carries.
//!
//! Each is the same shape of thing — a command taking more flags than a line of the
//! parser has room for — and each belongs to what it serves rather than to the
//! declaration of the tree.

use std::path::PathBuf;

use clap::Args;
use lemonfiber_core::bundle::run::LINES;

/// What the pass service was started with.
#[derive(Debug, Args)]
pub struct RawPass {
    /// The directory holding the pass key and the media server's live-stream paths.
    #[arg(long, value_name = "PATH", default_value = lemonfiber_core::pass::CONFIGURATION)]
    pub config: PathBuf,
    /// The address to answer at: the service's own on the network it shares with the
    /// guard.
    #[arg(long, value_name = "ADDRESS")]
    pub listen: std::net::SocketAddr,
}

/// What the web interface was asked for.
///
/// Declared as one thing rather than as three loose values on a variant, for the
/// same reason the bundle's flags are: the same three would otherwise be written
/// out again by whoever passes them on.
#[derive(Debug, Args)]
pub struct RawUi {
    /// The port to listen on. Without it, whichever one is free is used and the
    /// whole address is printed.
    #[arg(long, value_name = "PORT")]
    pub port: Option<u16>,
    /// Do not ask this desktop to open a browser.
    #[arg(long)]
    pub no_browser: bool,
    /// Serve the interface from this directory rather than from the binary.
    ///
    /// Without it, the web app built into this binary is served. Use it to try
    /// a build of the web app you made yourself.
    #[arg(long, value_name = "PATH")]
    pub assets: Option<PathBuf>,
    /// The largest file served from the directory `--assets` names, in mebibytes.
    ///
    /// A larger file is refused with a message naming this flag rather than read into
    /// memory. The web app built into this binary is not held to it.
    #[arg(
        long = lemonfiber_core::frontend::LARGEST_FLAG,
        value_name = "MIB",
        default_value_t = lemonfiber_core::frontend::LARGEST_MIB,
        value_parser = clap::value_parser!(u64).range(1..)
    )]
    pub largest_asset: u64,
    /// Offer this to your network, rather than to this machine only.
    ///
    /// Refused unless a password has been set. This surface can start, stop and
    /// reconfigure everything and reaches every password the system holds, so it is
    /// not offered to a network with nothing in front of it.
    #[arg(long)]
    pub lan: bool,
    /// Set the password this surface asks for, before it starts.
    ///
    /// Asked for at the keyboard and never on this line: a password typed as an
    /// argument is a password in your shell's history and in the list of processes
    /// this machine is running.
    #[arg(long)]
    pub set_password: bool,
    /// How what passes is carried.
    #[command(flatten)]
    pub transport: RawTransport,
}

/// How the web surface carries what passes over it.
///
/// Apart from the other flags because it is a different question — what reaches a
/// device rather than which devices it reaches — and because the one flag in it is the
/// one that turns a certificate on, which is worth being able to find on its own.
#[derive(Debug, Args)]
pub struct RawTransport {
    /// Serve it encrypted, with a certificate this program made and keeps.
    ///
    /// Off unless asked for. A browser warns about a certificate nobody it trusts
    /// signed, and learning to click past that warning costs more than plain text on
    /// a network you trust; a paired phone is different, because it pins this
    /// certificate instead of asking anybody. Needs `--port`: a paired phone keeps
    /// the address it was given.
    #[arg(long, requires = "port")]
    pub tls: bool,
}

/// What `support` says of itself in full.
pub(super) const SUPPORT: &str = "Gather everything a person helping you would ask for, with what looks like a password or a key replaced by a stand-in.\n\n\
     A bare run writes nothing. It collects, redacts, and reads the result back looking for anything that still resembles a credential, then says what the bundle would hold and how large it is — so the decision to make a file worth attaching to a public thread is taken after seeing what goes in it. Run it again with `--write` to produce it.\n\n\
     In service logs, and in what the checks quote, only what looks like a password or a key is replaced. A password that nothing marks as one stays, and so do titles, names of people and devices, and addresses. Read all of it before you share it.\n\n\
     Nothing is ever sent anywhere. The bundle is written here and stays here.";

/// What a support bundle was asked for.
///
/// Declared as one thing rather than as six loose values on a variant, because the same
/// six would otherwise be written out again by whoever passes them on — and a flag added
/// to one list and not the other is a flag that silently does nothing.
#[derive(Debug, Args)]
pub struct Asked {
    /// Produce the bundle, having seen what it would hold.
    #[arg(long)]
    pub write: bool,
    /// Where to write it, instead of into this directory.
    #[arg(long, value_name = "PATH")]
    pub out: Option<PathBuf>,
    /// How many log lines to take from each service.
    #[arg(long, value_name = "LINES", default_value_t = LINES)]
    pub logs: u32,
    /// Include media filenames, which are otherwise replaced.
    #[arg(long)]
    pub filenames: bool,
    /// Show one setting as it is, named exactly as the bundle names it.
    ///
    /// Repeatable, and refused without `--confirm` on the same run: a flag that
    /// publishes a credential is not one to honour because it turned up on a
    /// command line somebody copied.
    #[arg(long, value_name = "SETTING")]
    pub reveal: Vec<String>,
    /// Add the log of one service that is left out because it may say who did what.
    ///
    /// Repeatable, one service each, and refused without `--confirm` on the same run: the
    /// refusal says what that log may hold.
    #[arg(long, value_name = "SERVICE")]
    pub log_of: Vec<String>,
    /// Confirm showing the settings named by `--reveal` and adding the logs named by `--log-of`.
    #[arg(long)]
    pub confirm: bool,
}
