codes! {
    /// Raised when the stream guard does not refuse a key lemonfiber made at the media
    /// server for a service of its own.
    UNREFUSED = "GUARD-1" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The guard in front of the media server does not refuse a key lemonfiber made \
            there for a service of its own. Somebody holding a copy of that key could use it \
            through the guard, and nothing would say so. The key administers the whole media \
            server.",
        remedy: "Do what the message names: update the guard's plugin, or run lemonfiber seed so \
            the guard is told of the key.",
        household: fault,
    }
    /// Raised when somebody tried a key lemonfiber made at the media server through the
    /// stream guard, which refused it.
    TRIED = "GUARD-2" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "Somebody tried a key lemonfiber made at the media server for a service of its \
            own through the guard in front of it, which refused it. Nothing in the house uses \
            such a key there, so somebody holds a copy of it. A use of the key inside the \
            stack's networks or on this machine is not seen.",
        remedy: "Replace the key with lemonfiber credentials --rotate <name>, whose name the \
            message gives, and find out what runs at the address the message gives.",
        household: fault,
    }
    /// Raised when a guard beside the one in force still enforces what it was once handed.
    BESIDE = "GUARD-3" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "A guard that is not the one in force still runs and enforces what it was last \
            handed. Nothing tells it of a change, so a key lemonfiber made at the media server \
            since then is not one it refuses.",
        remedy: "Remove its plugin, as the message says, or have it guard the media server with \
            lemonfiber wiring fill.",
        household: fault,
    }
    /// Raised when the stream guard holds nothing to enforce.
    SHUT = "GUARD-4" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The guard in front of the media server was handed nothing to enforce yet, or \
            lost it, and lets nobody in until it is.",
        remedy: "Run lemonfiber seed, which hands it over.",
        household: fault,
    }
    /// Raised when the stream guard was not handed what it enforces since a restore.
    OWED = "GUARD-5" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "A backup was put back, and the guard in front of the media server has not been \
            handed what it enforces since. It may let nobody in, or go by an older list.",
        remedy: "Run lemonfiber seed, which hands it over. A start of the stack tries it too.",
        household: fault,
    }
}
