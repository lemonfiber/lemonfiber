//! The actions over what is installed beside the stack: which plugin, where it comes from,
//! what of it is approved or declined, and the grants it holds.

/// The actions whose command carries the plugin it acts on, by the id the record of
/// what is installed lists it under.
///
/// Every act on an installed plugin, and not an install: what an install puts on is
/// named by its source, and the plugin it holds is the source's to say.
pub const TAKES_PLUGIN: &[&str] = &[
    "plugin-update",
    "plugin-remove",
    "plugin-prove",
    "plugin-run",
    "credentials-revoke",
    "credentials-grant",
];

/// The actions whose command carries the credential a grant is of, by the setting the
/// credentials read lists it under: ending one grant to a third-party plugin, and giving
/// one a credential it waits for.
pub const TAKES_CREDENTIAL: &[&str] = &["credentials-revoke", "credentials-grant"];

/// The action whose command carries which demand recipe of the plugin is run.
pub const TAKES_RECIPE: &[&str] = &["plugin-run"];

/// The actions whose command carries where a plugin comes from: a name in the
/// catalogue, a directory on the machine, or a git repository at a revision.
pub const TAKES_SOURCE: &[&str] = &["plugin-install", "plugin-update"];

/// The actions whose command carries the values a recipe would carry elsewhere that
/// were approved, each as `value@destination`.
///
/// Apart from the offer, so agreeing to what a plugin does is never agreeing to what it
/// sends. A removal sends nothing anywhere, so it approves nothing.
pub const TAKES_APPROVED: &[&str] = &["plugin-install", "plugin-update", "plugin-run"];

/// The actions whose command carries each credential of another service the operator
/// declined to grant a third-party plugin, each as `setting@plugin`.
pub const TAKES_DECLINED: &[&str] = &["plugin-install", "plugin-update"];

/// The actions whose command carries approvals given apart from an offer: a plugin's
/// install, update and recipe, and a start, a switch and a stack update over the installs
/// and moves they offer.
pub const TAKES_APPROVALS: &[&str] = &[
    "plugin-install",
    "plugin-update",
    "plugin-run",
    "up",
    "switch",
    "update",
];
