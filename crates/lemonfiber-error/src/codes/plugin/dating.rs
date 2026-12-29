//! The `PLUGIN` codes of data another version than a service takes wrote.

codes! {
    /// Raised when data already there was written by an older version than a service takes.
    DATA_TOO_OLD = "PLUGIN-61" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service would start on data an older version of it wrote than it takes. It \
            would convert that data as it starts, one way, so nothing was started, stopped or \
            written, and what ran goes on running.",
        remedy: "Make a copy of the data, update the service where it is now to the version the \
            message names, and run this again; or start without the data, as the message says.",
        household: fault,
    }
    /// Raised when two sources say two versions wrote the data already there.
    DATA_CONTRADICTED = "PLUGIN-62" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "What lemonfiber wrote down of a service's data and the container that stands \
            on it name two versions, and the service does not run to say which. Nothing was \
            changed.",
        remedy: "Start the service as it is now, so it can say its version, and run this again.",
        household: fault,
    }
    /// Raised when nothing says which version wrote the data already there.
    DATA_UNDATED = "PLUGIN-63" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service takes data from one version on, and nothing says which version wrote \
            the data already there: it does not run, lemonfiber wrote nothing down, and no \
            container stands on it; or a backup of that service alone does not note it. Nothing was \
            changed.",
        remedy: "Start the service as it was, so it can say its version, and run this again; \
            for a backup, restore one of the whole stack instead.",
        household: fault,
    }
}
