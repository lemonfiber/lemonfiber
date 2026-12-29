//! How somebody is let in: the flags an invitation and a reset share, and a reset's own.

use clap::Args;

use super::RawAllowance;

/// Who is invited, and with what.
#[derive(Debug, Args)]
pub struct RawInvite {
    /// What they will sign in as.
    pub name: String,
    /// What the account is to let them watch.
    #[command(flatten)]
    pub allowance: RawAllowance,
    /// Whether to give a one-time code too.
    #[command(flatten)]
    pub code: RawCode,
}

/// Whether somebody gets a one-time code beside their link.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Args)]
pub struct RawCode {
    /// Give a one-time code too, for a television nobody can type a password on.
    ///
    /// It signs them in once at the media server. Whoever reads it can use it, so the
    /// link is the better way wherever a phone or a browser will do.
    #[arg(long)]
    pub code: bool,
}

/// Whose way in is given anew, and what else is to be done.
#[derive(Debug, Args)]
pub struct RawReissue {
    /// Whose account.
    pub name: String,
    /// Whether to give a one-time code too.
    #[command(flatten)]
    pub code: RawCode,
    /// A device of theirs is lost, so ask the request service to sign everybody out too.
    ///
    /// It can sign out nobody alone, so where it does, everybody in the household signs in
    /// there again.
    /// Without --confirm this says what it comes to and does nothing.
    #[arg(long)]
    pub lost: bool,
    /// Go ahead for a lost device.
    #[arg(long, requires = "lost")]
    pub confirm: bool,
}
