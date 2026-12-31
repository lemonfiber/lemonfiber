//! The service a household member answers an invitation at: the one media server key it acts
//! with, the server it acts on and the certificates that server may present to it, the
//! invitations it may act on, who claimed one, and the accounts it lets in again.

use async_trait::async_trait;

use super::Failure;

/// How the running media server tells a claimed account from one nobody has set a
/// password on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Claimed {
    /// It says whether an account has a password, and a password change after the issue
    /// time is a claim as well.
    HasPassword,
    /// It does not say, so a password change after the issue time is the only claim.
    OwnWrites,
    /// Not known: nothing is removed.
    Unknown,
}

/// One invitation the service may decline.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Declinable {
    /// The SHA-256 of its decline token, in lower-case hexadecimal.
    pub token: String,
    /// The media server's id for its account.
    pub account: String,
    /// The name the account was made under, which the decline page names.
    pub name: String,
    /// When it was issued, in seconds since the Unix epoch.
    pub issued: u64,
    /// When it lapses, in seconds since the Unix epoch.
    pub lapses: u64,
    /// The password the account holds until somebody chooses one, sealed under the
    /// invitation's secret as [`crate::sealing::seal`] writes it.
    pub sealed: String,
    /// Whether that password is a one-time code, which stops opening the account at the first
    /// sign-in with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(transform = crate::service::since::<1>)]
    pub code: bool,
    /// Whether the account stays where the invitation lapses: it was there before one, so it is
    /// switched off and never removed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(transform = crate::service::since::<2>)]
    pub keep: bool,
}

/// Every invitation the service may act on.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Invitations {
    /// How the running media server tells a claimed account. A service that speaks minor `2` is
    /// told it or not; one below is always told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::optional_since::<2>)]
    pub claimed: Option<Claimed>,
    /// Every invitation, open or lapsed.
    pub invitations: Vec<Declinable>,
    /// The fewest characters a chosen password may have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<1>)]
    pub least: Option<u32>,
}

/// The key a decline service holds and the certificates it accepts, each by its SHA-256 in
/// lower-case hexadecimal.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct KeyHeld {
    /// The SHA-256 of the key's bytes.
    pub key: String,
    /// The SHA-256 of each certificate the media server's internal TLS port may present.
    pub pins: Vec<String>,
    /// The media server it acts on, where it was told one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<1>)]
    pub server: Option<ActedOn>,
}

/// The media server the service acts on.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ActedOn {
    /// The API it answers in, as its plugin declares it.
    pub native: String,
    /// The address of its internal TLS port: its scheme, host and port.
    pub address: String,
    /// Whose locks for wrong passwords the service may take over there: everybody's where it is
    /// not told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<2>)]
    pub locks: Option<LocksOf>,
}

/// Whose locks for wrong passwords the service may take over. A lock of any other account is
/// left as it is, and nothing is written to that account, save to finish a hold that stands.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum LocksOf {
    /// Everybody's the media server holds an account for.
    Everybody,
    /// Those of these accounts alone.
    Named {
        /// The media server's id for each.
        accounts: Vec<String>,
    },
}

/// One invitation the service declined.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Declined {
    /// The SHA-256 of its decline token, in lower-case hexadecimal.
    pub token: String,
    /// The media server's id for the account made for it.
    pub account: String,
    /// When, in seconds since the Unix epoch.
    pub at: u64,
}

/// Why the service left an account as it was when its invitation's window closed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum LeftBecause {
    /// Somebody had set a password on it since the invitation was issued.
    Claimed,
    /// It administers the server.
    Administrator,
    /// It was already switched off.
    Disabled,
    /// The server no longer held it.
    Gone,
    /// The invitation was offered again under another issue time.
    Reoffered,
    /// The server answered for an account other than the one asked for.
    Unmatched,
}

/// What the service did with an account when its invitation's window closed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum TakenBack {
    /// Nobody was ever seen in it and every guard held: it was removed.
    Removed,
    /// Somebody had been in it, it was there before an invitation, or a guard did not hold: it
    /// was switched off and kept.
    SwitchedOff,
    /// It was left as it was.
    Left {
        /// Why.
        why: LeftBecause,
    },
}

/// One invitation the service took back, or looked at and left, as its window closed.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Lapsed {
    /// The SHA-256 of its decline token, in lower-case hexadecimal.
    pub token: String,
    /// The media server's id for the account made for it.
    pub account: String,
    /// The name the account was made under.
    pub name: String,
    /// When it was issued, in seconds since the Unix epoch.
    pub issued: u64,
    /// When it was taken back, in seconds since the Unix epoch.
    pub at: u64,
    /// What became of its account.
    pub outcome: TakenBack,
}

/// What came of choosing a password for an invited account.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Claiming {
    /// The account is theirs, under the password they chose.
    Claimed,
    /// The same, and a device signed in with the password from before may still be.
    ClaimedNotAlone,
    /// Whether the password was set could not be made certain, and the invitation stays open.
    NotCertain,
    /// The password was not set: one chosen with this invitation before is the one that counts.
    Earlier,
    /// The invitation was used already.
    Used,
    /// No invitation is open under that secret.
    NotOpen,
    /// The password is too short, and nothing changed.
    TooShort {
        /// The fewest characters it may have.
        least: u32,
    },
    /// The media server did not answer, and nothing changed.
    Unchanged,
}

/// Where a password was chosen.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ClaimedAt {
    /// On the page the service serves.
    Page,
    /// Through the core, over the contract.
    Contract,
}

/// One invitation somebody chose a password with, or began to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ClaimMade {
    /// The SHA-256 of the invitation's secret, in lower-case hexadecimal.
    pub token: String,
    /// The media server's id for the account.
    pub account: String,
    /// The name the account was made under.
    pub name: String,
    /// When, in seconds since the Unix epoch.
    pub at: u64,
    /// Where the password was chosen.
    pub by: ClaimedAt,
    /// Whether it is finished: one that is not was cut off, and whether the password took
    /// is not known.
    pub finished: bool,
    /// Whether a device signed in before the password was chosen may still be.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(transform = crate::service::since::<3>)]
    pub not_alone: bool,
}

/// One one-time code somebody signed in with.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CodeUsed {
    /// The media server's id for the account.
    pub account: String,
    /// When, in seconds since the Unix epoch.
    pub at: u64,
}

/// Every claim made, and every one-time code used.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Claims {
    /// Every claim, oldest first.
    pub claims: Vec<ClaimMade>,
    /// Every one-time code used, oldest first.
    pub codes: Vec<CodeUsed>,
}

/// Whether the service reaches the media server it acts on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Reaching {
    /// The media server answered and took the key.
    Answered,
    /// The media server answered and did not take the key.
    Refused,
    /// The media server did not answer.
    Silent,
    /// The service was handed no key or no media server.
    Unheld,
}

/// Why it could not be told whether the media server or somebody switched an account off.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum LockUntold {
    /// The lock was seen too long after it fell.
    Late,
    /// The media server dates it after now.
    Ahead,
    /// The wrong passwords counted do not explain it.
    Uncounted,
    /// Whether its invitation was declined or taken back could not be read.
    Unread,
    /// The media server would not let the account be read or written.
    Refused,
    /// No password opens the account, and nothing records why.
    Unrecorded,
    /// The service switched it off to end its sessions and was cut off before it switched it on.
    Unfinished,
}

/// How the lock on an account stands.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum LockStanding {
    /// No password opens the account until the lock is over.
    Held,
    /// The account is let in again.
    Lifted,
    /// Somebody switched the account off meanwhile, so it stays off.
    LeftOff,
    /// The account stays off, because who switched it off could not be told.
    NotTold {
        /// Why.
        why: LockUntold,
    },
}

/// What a hold set aside of an account, to be put back when it is over.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct HoldAside {
    /// What signed the account in, by the media server's own name for it.
    pub provider: String,
    /// How many wrong passwords it allowed, as the media server writes it.
    pub allowed: i64,
}

/// One account the media server locked for wrong passwords.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct LockedOut {
    /// The media server's id for the account.
    pub account: String,
    /// The account's name, where the server gave one.
    pub name: Option<String>,
    /// Whether it administers the media server.
    pub administrator: bool,
    /// When the media server locked it, in seconds since the Unix epoch.
    pub at: u64,
    /// Until when no password opens it, in seconds since the Unix epoch.
    pub until: u64,
    /// How it stands.
    pub standing: LockStanding,
    /// What the hold set aside, while it stands.
    pub aside: Option<HoldAside>,
    /// Since when the media server has refused to let the account be read or written, in
    /// seconds since the Unix epoch, where it does: until it no longer does, a hold on it is
    /// not lifted.
    pub refused_since: Option<u64>,
}

/// An entry of a lock in the media server's log that could not be read whole, so whose account
/// it is about is not known.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct UnreadLock {
    /// The media server's number for it, where that could be read.
    pub number: Option<u64>,
    /// When it was met, in seconds since the Unix epoch.
    pub met: u64,
}

/// Every account the media server locked for wrong passwords.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct LockedOuts {
    /// Every lock of the last thirty days, oldest first.
    pub locks: Vec<LockedOut>,
    /// Since when the service could not look for locks, in seconds since the Unix epoch,
    /// where it cannot now.
    pub unlooked_since: Option<u64>,
    /// Every entry of a lock of the last thirty days that could not be read whole.
    pub unread: Vec<UnreadLock>,
}

/// A decline service, told the key it acts with and the invitations it may act on.
#[async_trait]
pub trait Declining: Send + Sync {
    /// Switch an invitation off with `key` from now on, in place of the key it holds,
    /// reaching the media server only at its internal TLS port and accepting only a
    /// certificate whose SHA-256, in lower-case hexadecimal, is one of `pins`. `server` is
    /// the media server the key is for; none leaves the one it acts on.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn hold(
        &self,
        key: &str,
        pins: &[String],
        server: Option<ActedOn>,
    ) -> Result<(), Failure>;

    /// The key it holds and the certificates it accepts, or nothing where it holds no key.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn held(&self) -> Result<Option<KeyHeld>, Failure>;

    /// Act on `invitations` alone from now on.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn apply_invitations(&self, invitations: &Invitations) -> Result<(), Failure>;

    /// Every invitation it declined.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn refusals(&self) -> Result<Vec<Declined>, Failure>;

    /// Every invitation it took back, or looked at and left, as its window closed.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn lapses(&self) -> Result<Vec<Lapsed>, Failure>;

    /// Choose `password` for the account of the invitation `secret` opens.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn claim(&self, secret: &str, password: &str) -> Result<Claiming, Failure>;

    /// Every claim it recorded and every one-time code it saw used, without asking the media
    /// server.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn claims(&self) -> Result<Claims, Failure>;

    /// Every account the media server locked for wrong passwords, without asking it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably, and
    /// [`Failure::Unsupported`] where the media server lifts its own locks.
    async fn locks(&self) -> Result<LockedOuts, Failure>;

    /// The path under which it serves the page an invitation is answered on, with
    /// `{token}` where the token goes.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn page(&self) -> Result<String, Failure>;

    /// Whether it reaches the media server it acts on with the key it holds, asked of that
    /// server now and changing nothing there.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn reaches(&self) -> Result<Reaching, Failure>;
}
