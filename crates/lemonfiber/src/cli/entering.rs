//! How somebody is let in: the flags an invitation and a reset share, and a reset's own.

use clap::Args;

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

/// What a reset is told beside whose it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Args)]
pub struct RawReissue {
    /// Whether to give a one-time code too.
    #[command(flatten)]
    pub code: RawCode,
    /// A device of theirs is lost, so sign everybody out of the request service too.
    ///
    /// It can sign out nobody alone, so everybody in the household signs in there again.
    /// Without --confirm this says what it comes to and does nothing.
    #[arg(long)]
    pub lost: bool,
    /// Go ahead for a lost device.
    #[arg(long, requires = "lost")]
    pub confirm: bool,
}
