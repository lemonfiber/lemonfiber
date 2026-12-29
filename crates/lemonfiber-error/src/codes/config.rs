codes! {
    /// Raised when configuration exists and cannot be read.
    CONFIG_UNREADABLE = "CONFIG-1" {
        severity: Error,
        status: 500,
        leaves: Validation,
        since: "0.1.0",
        meaning: "Your settings exist and could not be read. Nothing has been changed — \
            lemonfiber will not guess at settings it cannot read.",
        remedy: "Check the file is readable. The message names its path.",
        household: fault,
    }
    /// Raised when configuration cannot be written.
    CONFIG_NOT_WRITTEN = "CONFIG-2" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "Your settings could not be saved. The change was not made and your existing \
            settings are untouched.",
        remedy: "Check the location is writable and has space.",
        household: fault,
    }
    /// Raised when there is nowhere to keep configuration.
    CONFIG_NOWHERE = "CONFIG-3" {
        severity: Error,
        status: 500,
        since: "0.1.0",
        meaning: "There is nowhere to keep settings, because setup has not chosen a location \
            yet.",
        remedy: "Run lemonfiber setup.",
        household: fault,
    }
    /// Raised when a file holding a credential can be read by more than its owner.
    CREDENTIALS_EXPOSED = "CONFIG-4" {
        severity: Warning,
        status: 500,
        since: "0.13.0",
        meaning: "A file holding a credential can be read by somebody other than its owner. \
            Nothing has been changed — this is the doctor reporting what it found.",
        remedy: "Take the permissions back to their owner. The message names each file.",
        household: fault,
    }
    /// Raised when configuration was written by a newer lemonfiber.
    CONFIG_TOO_NEW = "CONFIG-5" {
        severity: Error,
        status: 500,
        since: "0.14.0",
        meaning: "Your settings were written by a newer lemonfiber than the one running, so this \
            build will not write over them. Nothing has been changed — an older build writing \
            over a newer one's settings leaves a file neither version can make sense of, and no \
            way back to the one you had.",
        remedy: "Run the newer lemonfiber, or take this one forward with lemonfiber update \
            self. The message names both versions.",
        household: fault,
    }
    /// Raised when a setting's key or value spans more than one line.
    CONFIG_SPANS_LINES = "CONFIG-6" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "A value could not be saved because it has a line break in it. Nothing has been \
            changed — the settings file holds one setting per line, so the rest of the value \
            would have been read as settings you never chose.",
        remedy: "Check where the value came from, and set it to a single line. The message names \
            the settings file.",
        household: fault,
    }
    /// Raised where the operator's overlay changes services, merged over the project
    /// lemonfiber writes and held to nothing it vets.
    OVERLAY_UNVETTED = "CONFIG-8" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "Your overlay is merged over the project lemonfiber writes, last, and changes \
            the services it names. Nothing in it was held to what lemonfiber checks a \
            service against, so what those services can reach and do is yours to vouch for. \
            Nothing has been changed — this is the doctor reporting what it found.",
        remedy: "Keep the overlay to what the services need, or move a change into the stack's \
            own settings where one says it. The message names the overlay and each service \
            it changes.",
        household: fault,
    }
    /// Raised where a path is still recorded under the retired overlay setting, which is no
    /// longer read.
    OVERLAY_RETIRED = "CONFIG-9" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "A Compose file is still named under LEMONFIBER_OVERLAY, which lemonfiber no \
            longer reads: the overlay is the one file overlay.yml in its configuration \
            directory. Whatever the named file changed is not applied.",
        remedy: "Move the named file to overlay.yml in lemonfiber's configuration directory, \
            then remove the LEMONFIBER_OVERLAY line from the settings file. The message names \
            both paths.",
        household: fault,
    }
    /// Raised where the project directory still holds a Compose file of the stack's own
    /// that lemonfiber no longer reads.
    COMPOSE_RETIRED = "CONFIG-10" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "lemonfiber runs the one project it generates from the stack's manifest and \
            reads none of the stack's own Compose files. A file named here is one somebody \
            changed, or one a stack of its own still carries, and whatever it says is not \
            applied.",
        remedy: "Move whatever the file changed into overlay.yml in lemonfiber's configuration \
            directory, then delete the file. The message names each one.",
        household: fault,
    }
    /// Raised where a part that belongs to whoever claims it first is held by nobody, is
    /// held by somebody other than lemonfiber, or could not be asked who holds it.
    PART_UNCLAIMED = "CONFIG-11" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "A service that belongs to whoever claims it first is not held with the \
            credential lemonfiber minted for it: nobody holds it, so whoever reaches it first can \
            take it; somebody else holds it; or it could not be asked. Nothing has been changed \
            — this is the doctor reporting what it found.",
        remedy: "Run lemonfiber seed to claim a service nobody holds, or lemonfiber reset where \
            lemonfiber claimed it before. Where somebody else holds it and that was not you, do \
            what the message says: reset its configuration and run lemonfiber seed, or, where \
            its plugin keeps its accounts in another service, remove the plugin, delete the \
            directories named and install it again. The message names the service and the \
            secret lemonfiber holds for it.",
        household: fault,
    }
    /// Raised where the outside account a part is claimed through still shares data the
    /// outside service collects that lemonfiber asked it to opt out of.
    ACCOUNT_SHARING = "CONFIG-12" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "lemonfiber asks the outside service a part is claimed through, such as \
            plex.tv, to opt the account out of each optional collection of the household's data \
            it keeps, and reads each back. One named here was not read back as held, so the \
            account still shares that data. The part is claimed and works; nothing else has been \
            changed.",
        remedy: "Run the diagnosis again later: it asks for each opt-out again on every run. \
            Where it stays, turn the opt-out on in the outside account's own privacy settings. \
            The message names the opt-out and what the outside service answered.",
        household: fault,
    }
    /// Raised where a service that belongs to whoever comes to it first stays closed to the
    /// household because lemonfiber does not hold it yet.
    NOT_OPENED = "CONFIG-13" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "Whoever signs in to this service first becomes its owner, and lemonfiber does \
            not hold it yet. It runs, and it is published to nobody at home until lemonfiber \
            does. Nothing else is held up by it.",
        remedy: "Run lemonfiber seed, which makes lemonfiber hold it and then opens it. Where \
            the seed says that something is in the way, do that first and run it again.",
        household: fault,
    }
    /// Raised where the household reaches a service nobody owns, or whose owner lemonfiber
    /// cannot vouch for.
    OWNERLESS = "CONFIG-14" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The household reaches a service that belongs to whoever signs in to it first, \
            and lemonfiber does not hold it for certain: nobody owns it, it does not take the \
            key lemonfiber holds for it, it does not say who owns it, or you keep it unmanaged. \
            Whoever owns it can change everything in it. Nothing has been changed.",
        remedy: "Where you keep the service unmanaged, sign in to it now, so that it is yours. \
            Otherwise run lemonfiber seed and do what it says of the service the message names.",
        household: fault,
    }
}
