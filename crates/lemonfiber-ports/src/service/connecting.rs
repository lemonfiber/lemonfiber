//! Being let in to a media server lemonfiber does not run, and leaving it again.
//!
//! Its owner lets lemonfiber in once, by approving a code at that server or by signing in.
//! That session makes one account of lemonfiber's own and is ended. What opened it stays
//! with the filler: no answer carries a session, or what stands behind a code.

use super::Failure;
use async_trait::async_trait;

/// What the release a server runs is known to do with somebody who keeps guessing a
/// password.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Guessing {
    /// It locks an account a number of wrong passwords is set for, and no other.
    LocksWhereSet,
    /// It locks no account.
    LocksNone,
    /// Nothing is known of that release.
    NotKnown,
}

/// The server that answers, before anybody let lemonfiber in to it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Answering {
    /// The id it tells itself apart by.
    pub id: String,
    /// What its owner calls it.
    pub name: String,
    /// The release it runs, as it numbers itself.
    pub version: String,
    /// Whether the filler is made for that release.
    pub supported: bool,
    /// Whether its own first setup is done, without which it has no owner to let anybody in.
    pub set_up: bool,
}

/// A code its owner can approve at that server.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ApprovalCode {
    /// The code, as it is typed there.
    pub code: String,
    /// How many seconds it can be approved for.
    pub lasts_s: u32,
}

/// How its owner lets lemonfiber in.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(tag = "by", rename_all = "kebab-case", deny_unknown_fields)]
pub enum LetInBy {
    /// By the code last asked for, once they approved it.
    Code {},
    /// By signing in once. Neither is kept.
    SigningIn {
        /// The name of their account.
        name: String,
        /// Its password.
        password: String,
    },
}

impl std::fmt::Debug for LetInBy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Code {} => "Code",
            Self::SigningIn { .. } => "SigningIn",
        })
    }
}

/// The account lemonfiber is to have there.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OwnAccount {
    /// Its name.
    pub name: String,
    /// Its password, which lemonfiber minted.
    pub password: String,
}

impl std::fmt::Debug for OwnAccount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OwnAccount")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// What being let in came to. Whatever session it opened is ended by then.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "came-to", rename_all = "kebab-case", deny_unknown_fields)]
pub enum LetIn {
    /// The account was made, with every right the server has.
    Made {
        /// Its id there.
        id: String,
    },
    /// Nobody approved the code yet.
    Waiting {},
    /// The code can be approved no more.
    Lapsed {},
    /// The server would not take the name and the password.
    NotTheirs {},
    /// Whoever let it in may not make accounts there.
    NoAdministrator {},
    /// An account there has that name already. It was left as it is.
    NameTaken {},
}

/// Whether a folder of the stack is seen from the server, and by which libraries.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct FolderSeen {
    /// Whether the folder there holds the file it was asked about.
    pub seen: bool,
    /// The name of each library reading that folder, or one it is in.
    pub read_by: Vec<String>,
    /// Whether the server does not say which system it runs on, so the path of each library was
    /// compared as it is written, capital letters and slashes too.
    pub exactly: bool,
}

/// Connecting to a media server lemonfiber does not run.
#[async_trait]
pub trait Connecting: Send + Sync {
    /// Which server answers. Read without signing in, and nothing is written there.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn who(&self) -> Result<Answering, Failure>;

    /// What the release `version` of such a server is known to do with wrong passwords. No
    /// server is asked.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the filler refuses.
    async fn guessing(&self, version: &str) -> Result<Guessing, Failure>;

    /// Ask it for a code its owner can approve, answering the code, or nothing where it
    /// lets nobody in by one. The code last asked for is the one [`LetInBy::Code`] means.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn ask_in(&self) -> Result<Option<ApprovalCode>, Failure>;

    /// Make `account` there as whoever let lemonfiber in, and end the session that opened.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn let_in(&self, by: &LetInBy, account: &OwnAccount) -> Result<LetIn, Failure>;

    /// Whether the folder the server knows as `folder` holds `entry`, a file that is in the
    /// stack's folder already, named by the steps to it joined with `/`. Nothing is put there
    /// to be asked about, and of the server's libraries only those reading that folder are
    /// answered.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn sees(&self, folder: &str, entry: &str) -> Result<FolderSeen, Failure>;

    /// Remove lemonfiber's own account `id` there, signed in as it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses, and where `id` is not the
    /// account signed in as.
    async fn leave(&self, id: &str) -> Result<(), Failure>;
}
