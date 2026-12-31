//! The actions that change what the stack is set to: a configuration key, settings
//! given values, settings put back to their defaults, and a secret a service waits for
//! given its value.

/// The action whose command carries the configuration key it was given.
pub const TAKES_KEY: &[&str] = &["config-set"];

/// The actions whose command carries a value: the one a key is changed to, and the one a
/// secret is entered with.
pub const TAKES_VALUE: &[&str] = &["config-set", "settings-secret"];

/// The action whose command carries the secret a value is entered for.
pub const TAKES_SECRET: &[&str] = &["settings-secret"];

/// The action whose command carries each setting it changes with the value it is to hold.
pub const TAKES_VALUES: &[&str] = &["settings-set"];

/// The action whose command carries each secret of a VPN login given with the settings.
pub const TAKES_SECRETS: &[&str] = &["settings-set"];

/// The action whose command carries the settings it puts back to their defaults.
pub const TAKES_SETTINGS: &[&str] = &["settings-clear"];
