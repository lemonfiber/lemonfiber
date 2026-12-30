//! What the command line takes about a media server the operator runs themselves.

use clap::Subcommand;

/// Connecting a media server you run yourself.
#[derive(Debug, Subcommand)]
pub enum MediaServerCommand {
    /// Connect a media server you run yourself.
    ///
    /// Named on its own it reads your server and says what lemonfiber would make there,
    /// changes nothing, and prints a name for that offer; answering with that name is the
    /// yes. Your server is never started, stopped, updated or set up by lemonfiber.
    Connect {
        /// Its address, as other devices at home open it, such as `http://192.168.1.20:8096`.
        address: String,
        /// The address the household opens, where that is another.
        #[arg(long, value_name = "ADDRESS")]
        household: Option<String>,
        /// The SHA-256 of its certificate, where no public authority vouches for it and you
        /// compared it with the one your server shows.
        #[arg(long, value_name = "SHA256")]
        certificate: Option<String>,
        /// Agree that the request service starts over, where the offer says it does: every
        /// request, everybody it knows and the settings made in it are forgotten.
        #[arg(long)]
        agree_start_over: bool,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
    /// Reach the connected server at another address.
    ///
    /// Named on its own it reads the server there, changes nothing, and prints a name for
    /// that offer; answering with that name is the yes. Only the server that is connected
    /// can be moved to.
    Address {
        /// Its address, as other devices at home open it, such as `http://192.168.1.20:8096`.
        address: String,
        /// The address the household opens, where that is another.
        #[arg(long, value_name = "ADDRESS")]
        household: Option<String>,
        /// The SHA-256 of its certificate, where no public authority vouches for it and you
        /// compared it with the one your server shows.
        #[arg(long, value_name = "SHA256")]
        certificate: Option<String>,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
    /// Go on once you approved the code at your server, or sign in there once.
    ///
    /// With `--name` your password is asked for, used for that one sign-in and kept
    /// nowhere.
    LetIn {
        /// Sign in once as this administrator of your server, in place of the code.
        #[arg(long)]
        name: Option<String>,
    },
    /// Say under which path your server knows the folder lemonfiber keeps its media in.
    ///
    /// Needed where that is another path than here, for example where your server runs in a
    /// container. Your server is asked whether it sees a file that is there already; nothing
    /// is made or removed there or in the folder. `lemonfiber history` lists the change with
    /// the run that `lemonfiber undo` takes back.
    Folder {
        /// The path your server knows it under, such as `/media`.
        path: String,
    },
    /// Leave the connected server, and go back to the one lemonfiber runs.
    ///
    /// Named on its own it lists what lemonfiber made there and whose accounts would stay,
    /// changes nothing, and prints a name for that offer; answering with that name is the
    /// yes. Everybody keeps their account there unless you name them.
    Disconnect {
        /// Remove this person's account there too. May be given more than once.
        #[arg(long, value_name = "NAME")]
        remove: Vec<String>,
        /// End the connection though the server does not answer or something stays there.
        #[arg(long)]
        forget: bool,
        /// Agree that the request service starts over, where the offer says it does: every
        /// request, everybody it knows and the settings made in it are forgotten.
        #[arg(long)]
        agree_start_over: bool,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
}
