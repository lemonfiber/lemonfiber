codes! {
    /// Raised when a service is not answering yet.
    SERVICE_UNAVAILABLE = "SEED-1" {
        severity: Warning,
        status: 500,
        since: "0.1.0",
        meaning: "A service was not answering yet, so it was skipped. Nothing was changed for \
            it.",
        remedy: "Wait for it to finish starting, then run lemonfiber seed again.",
        household: fault,
    }
    /// Raised when a service rejects the credential lemonfiber holds.
    SERVICE_UNAUTHORISED = "SEED-2" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "A service rejected the credential lemonfiber holds, usually because it was \
            changed in the service's own interface.",
        remedy: "Have lemonfiber check the credentials it holds with lemonfiber doctor: it \
            names the one that is refused, and what gives one that works.",
        household: fault,
    }
    /// Raised when a service answers with something unusable.
    SERVICE_REFUSED = "SEED-3" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "A service answered in a way lemonfiber does not recognise, so it will not \
            guess at what would fix it.",
        remedy: "Nothing is known to fix this. Send a [support \
            bundle](https://lemonfiber.app/docs/fixing/the-support-bundle); the service's own \
            words are attached to the message.",
        household: fault,
    }
    /// Raised when a service answers that it does not offer what was asked.
    SERVICE_UNSUPPORTED = "SEED-4" {
        severity: Error,
        status: 500,
        since: "0.4.0",
        meaning: "A service answered that it does not offer what was asked: it speaks a release \
            this build does not, or cannot do this at all. Nothing was changed for it.",
        remedy: "Where the service's release is the cause, match it to the version lemonfiber \
            supports or update lemonfiber, then run lemonfiber seed again.",
        household: fault,
    }
    /// Raised when a service refuses what was asked because it never does what was asked.
    SERVICE_DISALLOWED = "SEED-5" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "A service answered that what was asked is something it never does, so \
            asking again would be refused the same way. Nothing failed on its side.",
        remedy: "Ask it for something it does.",
        household: fault,
    }
    /// Raised when a plugin was installed before it could do what was asked.
    SERVICE_BEHIND = "SEED-6" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The installed plugin does not do this yet, so nothing was changed.",
        remedy: "Update the plugin with lemonfiber plugin update, naming it, then try again.",
        household: fault,
    }
    /// Raised when the account a service is signed in to with is locked or switched off.
    SERVICE_CLOSED = "SEED-7" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The account a service was asked with is locked after too many wrong passwords, \
            or somebody switched it off. That says nothing against the password, and nothing was \
            changed.",
        remedy: "Open the account in the service itself, as the message says, then try again.",
        household: fault,
    }
}
