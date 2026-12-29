//! The setup wizard's flags, exactly as the command line gives them.
//!
//! Apart from the parser for room rather than for principle: setup takes more
//! flags than every other command put together, and a declaration that long sits
//! between the root command and the subcommand tree it belongs to.

use std::path::PathBuf;

/// What setup does, as its help says it whole.
pub(super) const ABOUT: &str = "\
Set up the stack by answering a few questions.

Interactive by default. Given the flags below, it runs unattended: each answers a \
question the wizard would otherwise ask, and `--yes` stands in for the confirmation. A \
non-interactive run missing a flag it needs is told which, rather than left waiting on \
input that will not come.

`--yes` installs nothing. Where the stack's first start would install a part this \
machine has never run and nobody says yes to it, the settings are saved, nothing is \
started and setup exits 1, naming the `lemonfiber up` that installs and starts and the \
`lemonfiber seed` that connects the services after it. With `--json` it asks nothing, at \
a terminal either, and then prints the answer `lemonfiber up` gives, with its `offer` \
and each install's `approvals`.";

/// The setup flags exactly as the command line gives them, before they are typed
/// and checked — a plain carrier so the parse is one argument, not a dozen.
///
/// This is also the command line's own declaration of them, flattened into the
/// subcommand: one list of flags rather than a definition here and a copy there,
/// which is a copy that only ever falls out of step in one direction.
#[derive(Default, clap::Args)]
pub struct RawSetup {
    /// Report where setup stands and ask nothing. Takes precedence over the
    /// answers below, so a run that asks where it is never also answers.
    #[arg(long)]
    pub status: bool,
    /// Apply without a prompt to confirm — required for an unattended run.
    #[arg(long)]
    pub yes: bool,
    /// How to fetch content: `both`, `usenet`, `torrent`, or `none`.
    #[arg(long, value_name = "PROTOCOLS")]
    pub protocols: Option<String>,
    /// Where the library and downloads live.
    #[arg(long, value_name = "PATH")]
    pub data_location: Option<PathBuf>,
    /// An indexer's API base URL.
    #[arg(long, value_name = "URL")]
    pub indexer_url: Option<String>,
    /// The indexer's API key.
    #[arg(long, value_name = "KEY")]
    pub indexer_key: Option<String>,
    /// Whether the indexer serves `usenet` or `torrent`; asked only where both are
    /// chosen and an indexer given.
    #[arg(long, value_name = "PROTOCOL")]
    pub indexer_protocol: Option<String>,
    /// The Usenet provider's hostname.
    #[arg(long, value_name = "HOST")]
    pub usenet_host: Option<String>,
    /// The port the Usenet provider answers on (defaults to 563).
    #[arg(long, value_name = "PORT")]
    pub usenet_port: Option<u16>,
    /// The Usenet account username.
    #[arg(long, value_name = "USER")]
    pub usenet_user: Option<String>,
    /// The Usenet account password.
    #[arg(long, value_name = "PASS")]
    pub usenet_pass: Option<String>,
    /// Whether the Usenet connection uses TLS (defaults to yes).
    #[arg(long, value_name = "BOOL")]
    pub usenet_tls: Option<bool>,
    /// How to serve the library: `docker`, `native`, or `none`.
    #[arg(long, value_name = "MODE")]
    pub library: Option<String>,
    /// The container user, as `UID:GID`.
    #[arg(long, value_name = "UID:GID")]
    pub service_user: Option<String>,
    /// Whether a VPN carries the torrent traffic. Where torrents are chosen and
    /// this is absent, the run proceeds unprotected and records that it did.
    #[arg(long, value_name = "BOOL")]
    pub vpn: Option<bool>,
    /// One of the VPN's settings the egress guard asks for, as `NAME=VALUE`. Repeat it
    /// for each.
    #[arg(long = "vpn-setting", value_name = "NAME=VALUE")]
    pub vpn_settings: Vec<String>,
    /// One of the VPN's secrets the egress guard asks for, as `NAME=VALUE`, by the name
    /// the secret store holds it under. Repeat it for each.
    #[arg(long = "vpn-secret", value_name = "NAME=VALUE")]
    pub vpn_secrets: Vec<String>,
    /// Whether others in the home will use it.
    #[arg(long, value_name = "BOOL")]
    pub household: Option<bool>,
    /// What to be told about: `problems`, `completions`, or `everything`.
    #[arg(long, value_name = "APPETITE")]
    pub notifications: Option<String>,
    /// Whether to bring the stack back when this machine starts, which installs what does;
    /// a no where it is not given.
    #[arg(long, value_name = "BOOL")]
    pub autostart: Option<bool>,
    /// Whether to keep watch in the background, which installs the guard; a no where it is
    /// not given.
    #[arg(long, value_name = "BOOL")]
    pub watch: Option<bool>,
    /// The house's language and region as a `language-REGION` tag, such as `nl-NL`; the
    /// one the host's `LANG` names where it is not given.
    #[arg(long, value_name = "TAG")]
    pub locale: Option<String>,
}

impl std::fmt::Debug for RawSetup {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RawSetup")
            .field("status", &self.status)
            .field("yes", &self.yes)
            .field("protocols", &self.protocols)
            .field("data_location", &self.data_location)
            .field("indexer_url", &self.indexer_url)
            .field("usenet_host", &self.usenet_host)
            .field("usenet_port", &self.usenet_port)
            .field("usenet_user", &self.usenet_user)
            .field("usenet_tls", &self.usenet_tls)
            .field("library", &self.library)
            .field("service_user", &self.service_user)
            .field("vpn", &self.vpn)
            .field("vpn_settings", &self.vpn_settings)
            .field("household", &self.household)
            .field("notifications", &self.notifications)
            .field("autostart", &self.autostart)
            .field("locale", &self.locale)
            .finish_non_exhaustive()
    }
}
