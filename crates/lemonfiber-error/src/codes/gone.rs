codes! {
    /// Raised when the tier that takes the library was confirmed without its own
    /// agreement.
    NEEDS_AGREEING = "GONE-1" {
        severity: Error,
        status: 500,
        since: "0.13.0",
        meaning: "The removal that takes the library was confirmed without its own agreement. \
            Destroying a library takes an answer given to that reading and no other.",
        remedy: "Read what would go, then answer that reading by its own name, as in lemonfiber \
            uninstall media --agreed <name>.",
        household: fault,
    }
    /// Raised when an agreement names a reading of this machine that is not the one
    /// standing now.
    ANOTHER_READING = "GONE-2" {
        severity: Error,
        status: 400,
        since: "0.13.0",
        meaning: "The agreement names a reading of this machine that is not the one standing \
            now, so acting on it would act on something nobody saw.",
        remedy: "Read it again, and answer the name it prints.",
        household: fault,
    }
    /// Raised when the backup a destructive removal takes first could not be taken.
    NOT_BACKED_UP = "GONE-3" {
        severity: Error,
        status: 500,
        since: "0.14.0",
        meaning: "The backup that comes before a destructive removal could not be taken, so \
            nothing was removed. What these removals destroy cannot be made again, so it is \
            taken behind a backup or not at all.",
        remedy: "Deal with whatever stopped the backup — the message carries its reason — then \
            ask for the removal again.",
        household: fault,
    }
    /// Raised when the backup a removal took could not be marked as the one a new install
    /// keeps.
    NOT_MARKED = "GONE-4" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The backup that comes before the removal was made, and could not be marked as \
            the one a new install leaves when it prunes its own. Nothing was removed. The message \
            names the backup and the reason.",
        remedy: "Make the directory the backups lie in writable, then ask for the removal again.",
        household: fault,
    }
    /// Raised where a removal would take away containers whose services keep files in volumes
    /// nobody named, and those files could not be carried over first.
    SERVICES_KEEP_FILES = "GONE-5" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service keeps files in a Docker volume without a name, which only its \
            container points to. They could not be copied to a directory of the service's own, \
            so nothing was removed. The message names the service and the reason.",
        remedy: "Do what the message says, then ask for the removal again, or ask for one that \
            leaves the files in the volume.",
        household: fault,
    }
}
