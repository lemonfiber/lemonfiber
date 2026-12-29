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
}
