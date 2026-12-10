codes! {
    /// Raised when a push endpoint is registered under a word that cannot name one.
    NOT_A_PUSH_NAME = "PUSH-1" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "That word cannot name a push endpoint. Its name travels in an address and the \
            journal, so it is lower-case letters, digits, dots, dashes and underscores, beginning \
            with a letter or a digit, and at most 64 characters.",
        remedy: "Name it after the phone it wakes, as in pixel-8.",
        household: fault,
    }
    /// Raised when a push endpoint is registered under a name another holds.
    PUSH_NAME_TAKEN = "PUSH-2" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A push endpoint by that name is already registered, and the message names it.",
        remedy: "Remove that one, or register this one under another name.",
        household: fault,
    }
    /// Raised when a push endpoint's address is not an `https` address at a host name of plain
    /// letters, digits and hyphens.
    PUSH_NOT_HTTPS = "PUSH-3" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A push endpoint is reached over https at a host name of plain letters, \
            digits and hyphens and nothing else, never an IP address, an internationalised \
            name or one ending in a dot, and the message names the one that is not.",
        remedy: "Register the https address the phone's distributor gives.",
        household: fault,
    }
    /// Raised when the keys a push endpoint gave cannot be encrypted to.
    PUSH_KEYS_UNREADABLE = "PUSH-4" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "The message would be encrypted to the keys given, and these are not a P-256 \
            public key and a 16-byte secret, each in base64url. Nothing was registered.",
        remedy: "Make a new WebPush key pair on the phone, and register that.",
        household: fault,
    }
    /// Raised when no push endpoint holds the name asked about.
    PUSH_NOT_REGISTERED = "PUSH-5" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "No push endpoint holds that name, so nothing was removed.",
        remedy: "List the push endpoints, and name one of them.",
        household: {
            said: "The house doesn't know this phone.",
            remedy: "Turn notifications on again in the app.",
        },
    }
    /// Raised when a browser's push service is asked of while browser waking is off.
    BROWSER_PUSH_OFF = "PUSH-6" {
        severity: Error,
        status: 403,
        since: "0.20.0",
        meaning: "Waking a browser goes through its vendor's push service, which leaves the \
            self-hosted posture through that vendor, and LEMONFIBER_BROWSER_PUSH is off, so \
            nothing was registered or answered.",
        remedy: "Switch LEMONFIBER_BROWSER_PUSH on to accept that, or wake a phone through a \
            UnifiedPush distributor the household runs.",
        household: {
            said: "This house doesn't notify browsers.",
            remedy: "Ask whoever runs the house.",
        },
    }
    /// Raised when no wake by an id is there for the session asking to read it.
    NO_WAKE_TO_READ = "PUSH-7" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "No wake by that id was sent in the last day to an endpoint this session \
            registered, so there is nothing to read.",
        remedy: "Read a wake from the session that registered the endpoint it woke, within a \
            day of it.",
        household: {
            said: "The house has nothing more to say about this.",
            remedy: "Open the app to see what's new.",
        },
    }
}
