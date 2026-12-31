use clap::Subcommand;

/// Changing the settings a service reads.
#[derive(Debug, Subcommand)]
pub enum SettingsCommand {
    /// Record a value for one or more settings at once, regenerating every entry that
    /// reads them.
    ///
    /// The settings named are checked together, so settings whose choices depend on each
    /// other move in one act. Named on its own it says what the change would come to — the
    /// entries it regenerates and the running services it restarts — changes nothing, and
    /// prints a name for that offer; answering with that name is the yes.
    ///
    /// A new VPN provider and its login go in one act: name each secret without a value, such
    /// as `gluetun:provider=mullvad gluetun:wireguard-key`. Answering the offer asks for each
    /// value, unshown at a terminal, and otherwise reads them from standard input, one to a
    /// line in the order they are named. The login is tried first, and all of it is kept or
    /// none.
    Set {
        /// Each setting and its value as `SETTING=VALUE`, such as
        /// `gluetun:countries=Belgium`, the value written exactly as given; and each secret of
        /// a VPN login by its name alone.
        #[arg(required = true, value_name = "SETTING=VALUE")]
        given: Vec<Named>,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
    /// Take your value away from one or more settings, so each declared default is written
    /// again.
    ///
    /// Named on its own it says what the change would come to and prints a name for that
    /// offer, as `set` does.
    Clear {
        /// Each setting, such as `gluetun:countries`.
        #[arg(required = true, value_name = "SETTING")]
        settings: Vec<String>,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
    /// Enter the value of a secret only you hold, which a service is held back waiting
    /// for, read from standard input and never from an argument.
    ///
    /// At a terminal it is asked for without being shown as it is typed; otherwise one line
    /// is read from standard input. A VPN login is tried first, and may replace the one held.
    /// Of any other secret only one a service waits for and that holds no value is taken.
    Secret {
        /// The secret, as `lemonfiber settings` and the service held back name it, such as
        /// `wireguard:private-key`.
        #[arg(value_name = "SECRET")]
        secret: String,
    },
}

/// One thing `settings set` is given: a setting with its value, or a secret by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// A setting and the value it is to hold.
    Setting(String, String),
    /// A secret, whose value is never given here.
    Secret(String),
}

/// Split at the first `=`, which no setting's name holds; without one it names a secret.
impl From<String> for Named {
    fn from(given: String) -> Self {
        match given.split_once('=') {
            Some((setting, value)) => Self::Setting(setting.to_owned(), value.to_owned()),
            None => Self::Secret(given),
        }
    }
}
