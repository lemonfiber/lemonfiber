codes! {
    /// Raised where the media server locked an account after wrong passwords and nobody can
    /// sign in with it for now.
    LOCKED = "LOCKOUT-1" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The media server locked an account after too many wrong passwords. Nobody can \
            sign in with it until the moment the message gives, and it is let in again by itself \
            after that. Devices that were signed in go on.",
        remedy: "Wait until then, or give the person a new way in at once with \
            lemonfiber reissue <name>.",
        household: fault,
    }
    /// Raised where an account the media server locked is still closed after the moment it
    /// should have been let in again.
    LEFT_CLOSED = "LOCKOUT-2" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "An account the media server locked after wrong passwords should have been let \
            in again and is still closed, so its person cannot sign in.",
        remedy: "Run lemonfiber doctor --fix, or give the person a new way in with \
            lemonfiber reissue <name>.",
        household: fault,
    }
    /// Raised where an account stays closed because what closed it could not be told.
    STAYS_CLOSED = "LOCKOUT-3" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "An account is closed, and whether the media server or somebody closed it could \
            not be told. It is left closed, because opening an account somebody closed on purpose \
            would let in whoever they shut out.",
        remedy: "Switch the account on at the media server if its person should get in, or give \
            them a new way in with lemonfiber reissue <name>.",
        household: fault,
    }
    /// Raised where one account was locked three times or more within a day.
    GUESSED_AT = "LOCKOUT-4" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The media server locked the same account three times or more within a day, so \
            somebody may be guessing at its password.",
        remedy: "Ask its person whether it was them. If it was not, make sure the password is a \
            long one, and that only people who should can reach the media server.",
        household: fault,
    }
    /// Raised where the stack cannot tell which accounts the media server locked.
    UNLOOKED = "LOCKOUT-5" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The stack cannot look for accounts the media server locked after wrong \
            passwords, so one locked meanwhile stays closed and may not be named.",
        remedy: "Make sure the media server and the decline service run. Somebody who cannot sign \
            in gets a new way in with lemonfiber reissue <name>, or by switching their account on \
            at the media server.",
        household: fault,
    }
    /// Raised where the media server never locks an account, however often its password is
    /// guessed at.
    NEVER_LOCKED = "LOCKOUT-6" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The media server never locks this account after wrong passwords, so whoever can \
            reach it can guess at the password without end.",
        remedy: "Run lemonfiber doctor --fix to have it locked after five wrong passwords, or set \
            a number at the media server.",
        household: fault,
    }
    /// Raised where this version of the media server locks no account, whatever it is told.
    LOCKS_NOBODY = "LOCKOUT-7" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "This version of the media server keeps a number of wrong passwords for each \
            account and never locks one by it, so whoever can reach it can guess without end.",
        remedy: "Give everybody a long password. Where lemonfiber doctor names an update of the \
            media server, take it with lemonfiber update stack.",
        household: fault,
    }
}
