//! The actions that change what the stack is set to: a configuration key, settings
//! given values, and settings put back to their defaults.

/// The action whose command carries the configuration key it was given.
pub const TAKES_KEY: &[&str] = &["config-set"];

/// The action whose command carries the value a key is changed to.
pub const TAKES_VALUE: &[&str] = &["config-set"];

/// The action whose command carries each setting it changes with the value it is to hold.
pub const TAKES_VALUES: &[&str] = &["settings-set"];

/// The action whose command carries the settings it puts back to their defaults.
pub const TAKES_SETTINGS: &[&str] = &["settings-clear"];
