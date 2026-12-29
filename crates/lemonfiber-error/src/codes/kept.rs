codes! {
    /// Raised when this run does not know where lemonfiber's own files go.
    NOWHERE_KNOWN = "KEPT-1" {
        severity: Error,
        status: 500,
        since: "0.10.0",
        meaning: "This run cannot say where lemonfiber keeps its own files. The configuration \
            and data directories are worked out from this machine's own conventions, and that \
            did not work here, so there is nothing to list and nothing safe to remove. Guessing \
            at the usual place would risk naming a directory that is somebody else's.",
        remedy: "Run this as the account that installed lemonfiber, on a machine with a home \
            directory it can read.",
        household: fault,
    }
    /// Raised when everything kept was to be removed while a service still runs.
    IN_USE = "KEPT-2" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service is still running, and its own files are among what would be removed. \
            Removing them from under it can leave a part of them behind. Nothing was removed.",
        remedy: "Stop the stack first with lemonfiber down, or have the services stopped and \
            everything removed in one go with lemonfiber uninstall configuration.",
        household: fault,
    }
    /// Raised when everything kept was to be removed while a job would not come off this machine.
    JOB_STAYS = "KEPT-3" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A job this machine keeps running for lemonfiber could not be taken off it. It \
            would go on starting at every login on a machine without lemonfiber's settings, and \
            nothing left here could name it. No file was removed.",
        remedy: "Have the job taken off with lemonfiber hosting remove and its name, then ask \
            for the removal again.",
        household: fault,
    }
}
