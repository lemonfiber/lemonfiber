//! What connecting the operator's own media server came to, or would make there.

use serde::Serialize;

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
    /// A library, once the operator asks for one.
    Library,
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
    /// What the release it runs is known to do with somebody who keeps guessing passwords,
    /// where the server was just proved.
    pub guessing: Option<Guessing>,
    /// The code its owner approves there, where the server offers one.
    pub code: Option<String>,
    /// The name of this offer, which an answer to it repeats; none where nothing is offered.
    pub agreement: Option<String>,
    /// How many connections of the services beside it could not be made yet.
    pub unwired: usize,
}
