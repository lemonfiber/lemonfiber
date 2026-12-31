//! What connecting the operator's own media server came to, or would make there.

use serde::Serialize;

use crate::instant::Instant;
use crate::ports::service::Guessing;

/// How the operator's own media server stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectionStanding {
    /// None is connected.
    None,
    /// It was proved, and nothing is made there until the operator says yes.
    Offered,
    /// It waits for its owner to approve the code, or to sign in once.
    Waiting,
    /// The code was not approved in time; another can be asked for.
    Lapsed,
    /// The server would not take the name and the password.
    NotTheirs,
    /// Whoever let lemonfiber in may not make accounts there.
    NoAdministrator,
    /// It is connected.
    Connected,
    /// It is connected, and what lemonfiber made there is taken out once the operator says yes.
    Leaving,
    /// Some of what lemonfiber made there is taken out and some is not yet, or was never seen
    /// to be.
    HalfLeft,
    /// It is left, and the server lemonfiber runs does not stand in its place yet.
    Returning,
    /// It was proved at another address, and is reached there once the operator says yes.
    Moving,
}

/// The operator's own media server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConnectedServer {
    /// The name its owner gave it.
    pub name: String,
    /// The release it ran when it was last proved.
    pub version: String,
    /// The address the operator gave.
    pub address: String,
    /// The address the household opens, where it is another.
    pub household: Option<String>,
    /// The SHA-256 of its certificate the operator agreed to, where they did.
    pub certificate: Option<String>,
    /// Whether it runs on this machine.
    pub on_this_machine: bool,
}

/// One thing lemonfiber makes there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "what", rename_all = "kebab-case")]
pub enum ConnectionMaking {
    /// An account of its own, which administers the server.
    Account {
        /// Its name.
        name: String,
    },
    /// The keys the services beside it reach the server with.
    Keys {
        /// What the name of each ends in.
        ending: String,
    },
    /// An account for each person invited, once they are.
    People,
}

/// One person lemonfiber made an account for there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConnectionPerson {
    /// Their name.
    pub name: String,
    /// Whether their account stays there.
    pub stays: bool,
}

/// One thing lemonfiber made there that is there still.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConnectionLeft {
    /// What it is called there.
    pub what: String,
    /// Why it is there still.
    pub why: String,
}

/// What leaving the server takes out of it, or took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConnectionLeaving {
    /// The account lemonfiber has there, which goes last; none where it was never let in.
    pub account: Option<String>,
    /// The name of each key lemonfiber made there.
    pub keys: Vec<String>,
    /// Each person lemonfiber made an account for there.
    pub people: Vec<ConnectionPerson>,
    /// Whether the server is left with all of it, since it does not answer.
    pub forgets: bool,
    /// What is there still, and why.
    pub left: Vec<ConnectionLeft>,
}

/// Whether the operator's own server sees a media folder of the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FolderSight {
    /// It sees a file that is in the folder.
    Seen,
    /// It sees no such file at the path it was asked about.
    NotSeen,
    /// The folder holds no file yet, so there is nothing to ask about.
    Empty,
    /// It was not asked, or did not answer.
    NotAsked,
}

/// A media folder of the stack, and whether the operator's own server sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConnectionFolder {
    /// The folder on this machine.
    pub path: String,
    /// The path that server is asked about it under.
    pub there: String,
    /// Whether that server sees it.
    pub seen: FolderSight,
    /// The name of each library there reading it, where that server answered.
    pub libraries: Vec<String>,
    /// Whether that server does not say which system it runs on, so its libraries were told by
    /// their paths as they are written, capital letters and slashes too.
    pub compared_exactly: bool,
}

impl ConnectionFolder {
    /// What is added where no library there was told to read it and paths were compared as they
    /// are written; nothing where they were not.
    #[must_use]
    pub const fn as_written(&self) -> &'static str {
        if self.compared_exactly {
            ". Your server doesn't say which system it runs on, so paths were compared exactly: \
             capital letters and slashes count"
        } else {
            ""
        }
    }
}

/// What connecting the operator's own media server came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConnectionReport {
    /// Whether this was a rehearsal.
    pub rehearsed: bool,
    /// How it stands.
    pub standing: ConnectionStanding,
    /// The server; none where none is connected.
    pub server: Option<ConnectedServer>,
    /// Everything lemonfiber makes there.
    pub makes: Vec<ConnectionMaking>,
    /// What lemonfiber asks there about the stack's media folders, in words, where the server
    /// is offered.
    pub reads: Vec<String>,
    /// Each media folder of the stack, where this reads how a connected server stands.
    pub folders: Vec<ConnectionFolder>,
    /// The media server lemonfiber runs that stops being used, where one is offered in its
    /// place: nobody watches through the stack from the yes until the offered one lets
    /// lemonfiber in.
    pub replaces: Option<String>,
    /// What nobody in the household can do meanwhile and what that waits for, in words: where
    /// connecting or leaving is offered, and until it is finished.
    pub meanwhile: Option<String>,
    /// The request service that starts over, where what is offered, connecting a server or
    /// leaving it, would have one do so: every request, everybody it knows and the settings
    /// made in it are forgotten.
    pub starts_over: Option<String>,
    /// What the release it runs is known to do with somebody who keeps guessing passwords,
    /// where the server was just proved.
    pub guessing: Option<Guessing>,
    /// The same in words, for whoever is to agree.
    pub guessing_said: Option<String>,
    /// The code its owner approves there, where the server offers one.
    pub code: Option<String>,
    /// When that code can be approved no more.
    pub code_ends: Option<Instant>,
    /// The name of this offer, which an answer to it repeats; none where nothing is offered.
    pub agreement: Option<String>,
    /// What leaving it takes out; none where it is not being left.
    pub leaving: Option<ConnectionLeaving>,
    /// How many connections of the services beside it could not be made yet.
    pub unwired: usize,
}
