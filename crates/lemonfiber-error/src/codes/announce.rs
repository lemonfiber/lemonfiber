codes! {
    /// Raised where a replay named no announce line, or one longer than a line can be.
    NO_LINE = "ANNOUNCE-1" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "A replay needs the announce line to decide, and none was given, or the one \
            given is longer than an announce line can be.",
        remedy: "Ask again with the whole announce line, as the channel delivered it.",
        household: fault,
    }
    /// Raised where a replay named a filter the announce watcher has not loaded.
    NO_SUCH_FILTER = "ANNOUNCE-2" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "The announce watcher has no filter loaded by that name, so a line cannot be \
            held against it.",
        remedy: "Name one of the filters lemonfiber announce show lists, or run \
            lemonfiber announce reload if it was added since.",
        household: fault,
    }
}
