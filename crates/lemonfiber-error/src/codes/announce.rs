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
    /// Raised where a request names a filter the announce watcher does not hold.
    NO_SUCH_FILTER = "ANNOUNCE-2" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "The announce watcher has no such filter, so nothing was done with it.",
        remedy: "Name one of the filters lemonfiber announce show lists, or run \
            lemonfiber announce reload if it was added since.",
        household: fault,
    }
    /// Raised where a filter is saved or switched on without a limit on its grabs.
    NO_FILTER_LIMIT = "ANNOUNCE-3" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "Every filter needs a limit on how much it downloads, and this one has none, so nothing was saved.",
        remedy: "Give it a limit, such as 5 a day. Look at your tracker's rules for how much it allows.",
        household: fault,
    }
    /// Raised where a filter's limit is not a whole number from 1 per hour, day or week.
    BAD_LIMIT = "ANNOUNCE-4" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "A filter's limit is a whole number of downloads, 1 or more, in an hour, a day or a week, and the one given is not, so nothing was saved.",
        remedy: "Give it as a number and hour, day or week, such as 5 a day.",
        household: fault,
    }
    /// Raised where a filter names something it cannot hold; the refusal names the field.
    BAD_FILTER = "ANNOUNCE-5" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "One part of the filter is missing or is not something the announce watcher can hold it to, so nothing was saved.",
        remedy: "Change the part named and save it again.",
        household: fault,
    }
    /// Raised where a filter is saved under a name another filter has.
    FILTER_NAME_TAKEN = "ANNOUNCE-6" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Another filter has that name, and two filters with one name cannot be told apart, so nothing was saved.",
        remedy: "Give it another name.",
        household: fault,
    }
    /// Raised where a filter names a tracker the announce watcher does not hold.
    NO_SUCH_TRACKER = "ANNOUNCE-7" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "The announce watcher does not know that tracker, so a filter cannot be held against it, and nothing was saved.",
        remedy: "Add the tracker in the announce watcher's own screen first, or name one lemonfiber announce show lists.",
        household: fault,
    }
    /// Raised where a filter delivers to a destination the announce watcher was not handed.
    NO_SUCH_DESTINATION = "ANNOUNCE-8" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "The announce watcher was not handed a destination by that name, so nothing could be delivered, and nothing was saved.",
        remedy: "Name one of the destinations lemonfiber announce show lists.",
        household: fault,
    }
    /// Raised where a filter changed since the caller read it.
    FILTER_CHANGED = "ANNOUNCE-9" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The filter was changed since it was shown to you, and doing this would write over that change, so nothing was changed.",
        remedy: "Read the filter again and decide on what it is now.",
        household: fault,
    }
    /// Raised where a filter is saved while the announce watcher cannot be asked what it holds.
    WATCHER_UNANSWERED = "ANNOUNCE-10" {
        severity: Error,
        status: 503,
        since: "0.20.0",
        meaning: "The announce watcher did not answer, so what the filter names could not be checked, and nothing was saved.",
        remedy: "Start the announce watcher, or wait until it answers, and save it again.",
        household: fault,
    }
    /// Raised where a filter lemonfiber did not make holds settings lemonfiber has no field for.
    SET_IN_WATCHER = "ANNOUNCE-11" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "This filter was made in the announce watcher's own screen and holds settings lemonfiber cannot keep, so taking it over would lose them, and nothing was changed.",
        remedy: "Set its limit in the announce watcher's own screen, or make a new filter in lemonfiber.",
        household: fault,
    }
    /// Raised where a filter lemonfiber did not make is switched or removed.
    NOT_OURS = "ANNOUNCE-12" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "This filter was made in the announce watcher's own screen, so it is not lemonfiber's to switch or remove, and nothing was changed.",
        remedy: "Save it in lemonfiber with a limit to make it lemonfiber's own, or change it in the announce watcher's own screen.",
        household: fault,
    }
    /// Raised where this machine will not supply the randomness a new filter's id is made of.
    NO_FILTER_ID = "ANNOUNCE-13" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A new filter is told apart from every other by an id made of randomness, and this machine supplied none, so nothing was saved.",
        remedy: "Save it again. If it keeps happening, restart the machine.",
        household: fault,
    }
}
