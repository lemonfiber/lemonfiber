//! Raised over who can get in to an account of the household.

codes! {
    /// Raised where an account of the media server opens without a password.
    TO_ANYBODY = "OPEN-1" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "An account at the media server has no password, so anybody who can reach it and \
            knows the name can sign in with it.",
        remedy: "Run lemonfiber reissue <name>, which ends that at once and gives its person a \
            way to choose a password. For an account that administers the media server, set a \
            password for it there.",
        household: fault,
    }
    /// Raised where a reset that was cut off left an account without the right to administer the
    /// media server.
    RIGHT_OWED = "OPEN-2" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A reset takes the right to administer the media server from an account for a \
            moment and gives it back as its last step. One was cut off in between, so somebody \
            who administered the media server does not any more.",
        remedy: "Run lemonfiber reissue <name> on the machine lemonfiber runs on, which finishes \
            that reset: it gives the right back and shows a new password once.",
        household: fault,
    }
}
