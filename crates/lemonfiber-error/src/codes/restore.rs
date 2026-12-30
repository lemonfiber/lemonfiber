codes! {
    /// Raised when a backup archive cannot be read to decide a restore.
    CORRUPT = "RESTORE-1" {
        severity: Error,
        status: 500,
        since: "0.3.0",
        meaning: "The archive could not be read. Most often it is truncated, or is not a \
            lemonfiber backup. Nothing was touched.",
        remedy: "Check the archive, or restore from a different backup.",
        household: fault,
    }
    /// Raised when an archive was written by a newer lemonfiber than this one.
    TOO_NEW = "RESTORE-2" {
        severity: Error,
        status: 500,
        since: "0.3.0",
        meaning: "The archive was written by a newer lemonfiber than this one, and may hold \
            configuration this version would not restore correctly. Nothing was touched.",
        remedy: "Update lemonfiber to at least the version that made the backup, then restore.",
        household: fault,
    }
    /// Raised when an archive's format cannot be restored by this build.
    INCOMPATIBLE = "RESTORE-3" {
        severity: Error,
        status: 500,
        since: "0.3.0",
        meaning: "The archive's format cannot be restored by this build. Restoring it could \
            leave the configuration in a state neither version expects. Nothing was touched.",
        remedy: "Restore it with the lemonfiber that made it, which the refusal names.",
        household: fault,
    }
    /// Raised when an archive holds a member that would be written outside its area.
    UNSAFE = "RESTORE-4" {
        severity: Critical,
        status: 500,
        since: "0.3.0",
        meaning: "The archive holds an entry naming a path that leaves the directory it belongs \
            in, which a genuine lemonfiber backup never does. It is refused and nothing was \
            touched.",
        remedy: "Do not restore this archive. It is corrupt, or was tampered with.",
        household: fault,
    }
    /// Raised when a restore onto a different data root awaits the operator's consent.
    NEEDS_REPOINT = "RESTORE-5" {
        severity: Warning,
        status: 500,
        since: "0.3.0",
        meaning: "The archive was taken against a different data root. Restoring it unchanged \
            would keep a setting naming a location that is not on this machine.",
        remedy: "Re-run the restore with --repoint to accept moving it to this machine's data \
            root.",
        household: fault,
    }
    /// Raised when an archive could not be unpacked.
    NOT_RESTORED = "RESTORE-6" {
        severity: Error,
        status: 500,
        since: "0.3.0",
        meaning: "Part of what the backup holds was put in place, and what it replaced could \
            not all be put back. Nothing is lost: the message names what lies where.",
        remedy: "Check the locations the message names can be written, then run any command \
            that changes something: it puts everything back as it was first.",
        household: fault,
    }
    /// Raised when a restore could not be shown that nothing is writing to a database.
    STILL_RUNNING = "RESTORE-7" {
        severity: Error,
        status: 500,
        since: "0.9.0",
        meaning: "The stack was not confirmed stopped, so nothing was touched. A restore writes \
            over the service databases, and an engine that will not say whether the services are \
            running is refused as firmly as one that says they are.",
        remedy: "Stop the stack, check the container engine is answering, then restore again.",
        household: fault,
    }
    /// Raised when a name does not name one of the backups this machine kept.
    NOT_KEPT_HERE = "RESTORE-8" {
        severity: Error,
        status: 500,
        since: "0.9.0",
        meaning: "The name you gave is not one of the backups kept here. A restore by name \
            reaches one of the archives this machine took, which are files in a single \
            directory; a name carrying a path, or climbing out of that directory, is refused \
            rather than followed. Nothing was touched.",
        remedy: "Ask for one of the backups by the name it was written under.",
        household: fault,
    }
    /// Raised when this run has nowhere it knows to look for an archive.
    NOWHERE_KEPT = "RESTORE-9" {
        severity: Error,
        status: 500,
        since: "0.9.0",
        meaning: "This run has nowhere it knows to look for a backup. Archives are kept in \
            lemonfiber's own directory, and this machine would not say where that is. Nothing \
            was touched.",
        remedy: "Set a home directory for this user, then restore again.",
        household: fault,
    }
    /// Raised when a backup's settings could not be pointed at this machine's data root.
    NOT_REPOINTED = "RESTORE-10" {
        severity: Error,
        status: 500,
        since: "0.9.0",
        meaning: "The settings in the backup name the data root it was taken with, and could \
            not be changed to this machine's before they were put in place. Nothing was moved.",
        remedy: "Check the configuration directory can be written, then restore again.",
        household: fault,
    }
    /// Raised when consent was given for a listing that no longer stands.
    MOVED_ON = "RESTORE-11" {
        severity: Warning,
        status: 400,
        since: "0.9.0",
        meaning: "What you agreed to is not what this backup would do now. A fresh look at the \
            archive lists something else, so something changed between reading the listing and \
            answering it. Nothing was overwritten.",
        remedy: "Ask what the backup holds again, and read what it says now.",
        household: fault,
    }
    /// Raised when the archive holds trees lemonfiber does not manage.
    NOT_OURS = "RESTORE-12" {
        severity: Error,
        status: 500,
        since: "0.14.0",
        meaning: "The archive holds a setup lemonfiber does not manage. It was captured before \
            lemonfiber took over, so putting it back means writing into directories that are not \
            lemonfiber's to write to. Nothing was touched.",
        remedy: "Unpack it yourself with tar -xzf, into the paths the message names.",
        household: fault,
    }
    /// Raised when a restore could not forget who holds the parts whose state it puts back.
    CLAIM_UNFORGOTTEN = "RESTORE-13" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The record that lemonfiber claimed the services this backup puts back could \
            not be read or could not be updated, so nothing was touched. A record that outlived \
            the state it describes would keep a service running on a claim its restored state \
            never made.",
        remedy: "Check baseline.json in lemonfiber's configuration directory can be read and \
            written, then restore again.",
        household: fault,
    }
    /// Raised where what an update that was cut off kept, or what was stored since, is still
    /// where it was moved out of the way.
    SET_ASIDE_KEPT = "RESTORE-14" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "An update of a plugin, or the undo of one, had been cut off, and data of that \
            plugin was moved out of the way, with the passwords in it: by a restore of \
            everything, by the removal of the plugin, or when the version before was put back \
            in place of one that had been in use. Nothing uses it, and lemonfiber does not \
            delete it, because it may hold something you want to keep.",
        remedy: "Look whether you still need what it holds, then delete the directory named \
            beside it.",
        household: fault,
    }
    /// Raised when an archive holds a service's files of a later release than the one this
    /// machine runs.
    NEWER_DATA = "RESTORE-15" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The archive holds the files of a service at a later release than the one this \
            machine runs, which may not be able to read them. Nothing was stopped and nothing was \
            changed. The message names both releases.",
        remedy: "Update what brings that service first, as the message says, then restore.",
        household: fault,
    }
    /// Raised where the backup a restore first makes of what it replaces cannot be made.
    NOT_BACKED_UP = "RESTORE-16" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A restore first backs up what it replaces, so there is a way back where what it \
            puts back does not work. That backup cannot be made, for want of room or for another \
            reason. Nothing was changed. The message says why, and what the restore replaces for \
            good without it.",
        remedy: "Put right what the message says stands in its way, then restore again. Going on \
            without a backup is an answer of its own: --without-backup with the name the message \
            gives, or without_backup over the web API.",
        household: fault,
    }
    /// Raised while a restore still owes a service its connections with the others, or a try of
    /// the credentials it put back.
    NOT_RECONCILED = "RESTORE-17" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "A restore put services back that were not connected to each other again yet, or \
            whose credentials nobody has tried since. The first start of each does both. The \
            message names every service it is still owed.",
        remedy: "Start what it names with lemonfiber up.",
        household: fault,
    }
    /// Raised when a choice for somebody a restore brought back names nobody it can be made for.
    NOT_NAMED = "RESTORE-18" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "Somebody is kept out by name only where the last restore names them as coming \
            back and waits for your yes. The name given is none of those, or no restore waits for \
            a yes. The message says whom the restore does name.",
        remedy: "Look at whom the restore names with lemonfiber household, then name one of them.",
        household: fault,
    }
    /// Raised when a choice for somebody a restore brought back cannot be made for them.
    CHOICE_REFUSED = "RESTORE-19" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The account lemonfiber signs in with, and the last one that administers the media \
            server, are not kept out, because nobody could look after it then. Nothing was \
            changed.",
        remedy: "Say yes to who comes back with that account among them. Once the media server \
            runs, let somebody else administer it, then switch the account off there.",
        household: fault,
    }
    /// Raised when a choice for somebody a restore brought back answers an offer that has moved.
    CHOICE_MOVED = "RESTORE-20" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "What the choice was agreed to is not what follows from it now, so nothing was \
            changed.",
        remedy: "Ask for it again without an answer, read what follows, and answer the offer it \
            prints.",
        household: fault,
    }
    /// Raised while what a restore put back has not been healthy since.
    NOT_HEALTHY_SINCE = "RESTORE-21" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "A restore put services back that have not been healthy since. The backup made \
            just before it is kept for as long, because it holds the last state that is known to \
            have worked. The message names the services, the backup and the command that puts it \
            back.",
        remedy: "Start them with lemonfiber up. Where they stay unhealthy, put that backup back. \
            Where you do not need it, you may delete it.",
        household: fault,
    }
    /// Raised while the media server's plugin cannot tell which accounts have a password.
    PASSWORDS_UNTOLD = "RESTORE-22" {
        severity: Warning,
        status: 409,
        since: "0.20.0",
        meaning: "The media server's plugin offers no way to try whether an account opens without \
            a password. Where the household's accounts are held on this computer, a restore of \
            them switches every one off but lemonfiber's own, since nobody could tell which of \
            them lets anybody in.",
        remedy: "Update the plugin the message names.",
        household: fault,
    }
}
