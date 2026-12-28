codes! {
    /// Raised when what this machine has pulled could not be read.
    NOT_CHECKED = "UPDATE-1" {
        severity: Error,
        status: 500,
        since: "0.14.0",
        meaning: "What is running could not be read, so no update was worked out. Which version \
            each service stands on is the container engine's answer, and it did not give one. \
            Nothing was changed.",
        remedy: "Start the container engine, then ask again.",
        household: fault,
    }
    /// Raised when the service an update was narrowed to is not one the stack declares.
    NO_SUCH_SERVICE = "UPDATE-2" {
        severity: Error,
        status: 500,
        since: "0.14.0",
        meaning: "An update was narrowed to one service by a name the stack does not declare. A \
            name matching nothing would otherwise read as a stack already up to date, so it is \
            refused instead. Nothing was changed.",
        remedy: "Name one of the services the stack declares; the message lists them.",
        household: fault,
    }
    /// Raised when transfers are still in flight and the run was not asked to wait.
    STILL_TRANSFERRING = "UPDATE-3" {
        severity: Warning,
        status: 500,
        since: "0.14.0",
        meaning: "Something is still coming down, and the run was not asked to wait. Updating \
            stops the download clients, and what is part-way down does not always resume where \
            it left off — so a run that would interrupt one is refused rather than carried out. \
            Nothing was changed.",
        remedy: "Let them finish with lemonfiber update stack --confirm --wait, or wait and \
            ask again.",
        household: fault,
    }
    /// Raised when the stack came down for a backup that was not made, and something of it
    /// would not start again.
    CAPTURE_LEFT_IT_DOWN = "UPDATE-4" {
        severity: Error,
        status: 500,
        since: "0.14.0",
        meaning: "What the update stops was stopped so the backup could run against databases \
            nothing was writing to, and the backup was not made. Nothing was updated and \
            nothing opened its state on a newer image, so there is nothing to undo — but not \
            everything that was stopped started again. The message names what is down.",
        remedy: "Start it again with lemonfiber up, then fix what stopped the backup and ask \
            again.",
        household: fault,
    }
    /// Raised when the stack came down for a backup that was not made, and runs again.
    BACKUP_NOT_MADE = "UPDATE-6" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "An update makes a backup first, and this one was not made. Everything stopped \
            for it runs again. Nothing was updated.",
        remedy: "Read why the backup was not made, fix that, and ask for the update again.",
        household: fault,
    }
    /// Raised where an update names an offer that is not the one a fresh look at the
    /// releases builds.
    UPDATE_MOVED = "UPDATE-5" {
        severity: Warning,
        status: 400,
        since: "0.18.0",
        meaning: "What was agreed to is not what the update would apply now. A newer release \
            arrived, or one was withdrawn, since the update was rehearsed, so nothing was \
            updated.",
        remedy: "Rehearse the update again, and answer the offer it gives now.",
        household: fault,
    }
    /// Raised when a plugin is updated while another update of one runs.
    ANOTHER_RUNS = "UPDATE-7" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "Another update of a plugin is running on this machine. One runs at a time, \
            since each keeps the version it replaces until it holds. Nothing was changed.",
        remedy: "Wait for it to finish, then ask again.",
        household: fault,
    }
    /// Raised when an update of a plugin that was cut off could not be put back.
    CUT_OFF = "UPDATE-8" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "An update of a plugin was cut off after it began writing, and the version \
            from before it could not be put back yet. Nothing was started. That version is kept \
            with its data, and the next command tries again. The message names the plugin and \
            what stands in the way.",
        remedy: "Fix what stands in the way, then ask again, or take the plugin off the machine \
            with lemonfiber plugin remove.",
        household: fault,
    }
}
