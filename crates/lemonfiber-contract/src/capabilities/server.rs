//! `server.connect`: what a filler is asked where its server may be one lemonfiber does not
//! run.
//!
//! A facet: the core asks it of the service that fills `media.serve`, where that service
//! speaks it. Which server answers, being let in by its owner, whether it sees the stack's
//! folder, and leaving it.

use lemonfiber_ports::service::{
    Answering, ApprovalCode, Connecting, FolderSeen, Guessing, LetIn, LetInBy, OwnAccount,
};

use super::identity::source;
use crate::conformance::Placeholder;

/// The name the conformance cases make an account of lemonfiber's own under.
const OURS: &str = "conformance-lemonfiber";

/// The release the conformance case asks about.
const RELEASE: &str = "0.0";

/// An entry no folder of the conformance upstream holds.
const ENTRY: &str = ".conformance-unheld";

crate::contract! {
    /// `server.connect`: a server lemonfiber does not run, connected and left.
    pub mod connect = "server.connect" @ 1 {
        impl Connecting {
            /// Which server answers, read without signing in.
            fn who() -> Answering where asks = Asked {};
            /// What one release is known to do with wrong passwords, asking no server.
            fn guessing(str version: &str) -> Guessing where asks = Asked {
                version: RELEASE.to_owned(),
            };
            /// Ask for a code its owner can approve, or nothing where it lets nobody in by one.
            fn ask_in() -> Option<ApprovalCode> where asks = Asked {};
            /// Make lemonfiber's own account as whoever let it in, and end the session that opened.
            fn let_in(refer by: &LetInBy as LetInBy, refer account: &OwnAccount as OwnAccount) -> LetIn where asks = Asked {
                by: LetInBy::SigningIn {
                    name: Placeholder::Upstream("username".to_owned()).written(),
                    password: Placeholder::Upstream("password".to_owned()).written(),
                },
                account: OwnAccount {
                    name: OURS.to_owned(),
                    password: Placeholder::Minted.written(),
                },
            };
            /// Whether a folder of the stack is seen there, and by which libraries.
            fn sees(str folder: &str, str entry: &str) -> FolderSeen where asks = Asked {
                folder: crate::capabilities::FOLDER.to_owned(),
                entry: ENTRY.to_owned(),
            };
            /// Remove lemonfiber's own account, signed in as it.
            fn leave(str id: &str) -> () where asks = Asked {
                id: Placeholder::answer(source::CAPABILITY, source::MAJOR, "whoever", "/id").written(),
            };
        }
    }
}
