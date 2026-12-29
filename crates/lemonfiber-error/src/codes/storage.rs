codes! {
    /// Raised when the data root cannot hardlink, so imports must copy.
    COPY_ONLY = "STORAGE-1" {
        severity: Warning,
        status: 500,
        since: "0.2.0",
        meaning: "The data location cannot hardlink, so imports copy: each takes minutes rather \
            than being instant, uses twice the disk while it runs, and torrents cannot seed from \
            the library copy. Where the filesystem type explains it — exFAT, FAT, SMB, NFS, the \
            WSL2 boundary — the message names that.",
        remedy: "Choose a location that hardlinks, or continue in copy mode. The services are \
            configured to copy, so imports still work.",
        household: fault,
    }
    /// Raised when the data root exists but cannot be written to.
    ROOT_UNWRITABLE = "STORAGE-2" {
        severity: Error,
        status: 500,
        since: "0.2.0",
        meaning: "The data location exists and cannot be written to. The services have to own \
            what they import, so every import fails far from where the cause shows.",
        remedy: "Give the account that runs the services write access to the data location.",
        household: fault,
    }
    /// Raised when the data root is not there to test.
    ROOT_ABSENT = "STORAGE-3" {
        severity: Error,
        status: 500,
        since: "0.2.0",
        meaning: "The data location could not be reached. A stack that wrote into a missing \
            mount point would build a phantom library on the system disk.",
        remedy: "Check the location exists and any drive holding it is connected.",
        household: fault,
    }
    /// Raised when the volume holding the data root is nearly full.
    SPACE_LOW = "STORAGE-4" {
        severity: Warning,
        status: 500,
        since: "0.2.0",
        meaning: "Free space is low, or is projected to run out against what is already queued. \
            A disk that fills partway through an import leaves half a file behind and stalls the \
            queue.",
        remedy: "Free space on the data location, thin the download queue, or move it to a \
            larger volume.",
        household: fault,
    }
    /// Raised when the data root used to hardlink and no longer does.
    DEGRADED = "STORAGE-5" {
        severity: Error,
        status: 500,
        since: "0.2.0",
        meaning: "The data location used to hardlink and no longer does — usually a drive that \
            came back mounted with different options. Every import since has been copying.",
        remedy: "Check how the data location is mounted, and remount it as it was. A network \
            share remounted without the right options is the common cause.",
        household: fault,
    }
    /// Raised when the operator owns the data root but the services cannot write it.
    SERVICE_DENIED = "STORAGE-6" {
        severity: Error,
        status: 500,
        since: "0.2.0",
        meaning: "You own the data location and the containers cannot write it: they run as one \
            user and group, and the directory's ownership and mode do not allow them. Imports \
            fail inside the services.",
        remedy: "Give the service user ownership of the data location, or write access to it.",
        household: fault,
    }
    /// Raised where a service would see more than one mount beneath the data location,
    /// so anything imported between them is copied rather than linked.
    SPLIT_MOUNTS = "STORAGE-7" {
        severity: Warning,
        status: 500,
        since: "0.15.0",
        meaning: "A service sees more than one mount beneath the data location, so each is its \
            own filesystem inside the container and a file moved between them is copied rather \
            than linked. Nothing is broken — imports take longer and use twice the space.",
        remedy: "Mount the data location once and keep the downloads and the library as \
            directories beneath it. Where the layout is deliberate, lemonfiber doctor --accept \
            storage.single-mount settles it.",
        household: fault,
    }
    /// Raised where a location that stopped hardlinking leaves the stack copying in a
    /// mode it was not set up for.
    COPYING_SINCE_DEGRADED = "STORAGE-8" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "The stack is copying imports where it was set up to hardlink them, because the \
            data location stopped hardlinking under it. Imports still work, using twice the \
            disk.",
        remedy: "Restore the location's hardlink support, then run the storage check again.",
        household: fault,
    }
    /// Raised where `DATA_ROOT` names an NFS export lemonfiber cannot write into the mount
    /// options, so no project is written from it.
    ROOT_REFUSED = "STORAGE-9" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "DATA_ROOT names an NFS export whose server is not a host name or an address, \
            or whose export is not an absolute path free of characters that would change the \
            mount options. Written as it stands it would mount something other than what it \
            says, so the project is not written from it.",
        remedy: "Set DATA_ROOT to an absolute path or to nfs://<server>/<export> with lemonfiber \
            config set DATA_ROOT, which checks it before it is kept.",
        household: fault,
    }
    /// Raised where a service runs as another user than the one owning its files, or
    /// lemonfiber as another than the services it keeps files for.
    FILES_OUT_OF_REACH = "STORAGE-10" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The user the services run as, the files each keeps and the user lemonfiber \
            runs as do not agree, so one of them cannot read what it needs. A change of PUID or \
            PGID, by hand or by a restore, leaves this behind.",
        remedy: "Set PUID and PGID back to what they were before the change with lemonfiber \
            config set, then start the services again.",
        household: fault,
    }
    /// Raised when the volume the services keep their configuration and databases on is low.
    SERVICES_SPACE_LOW = "STORAGE-11" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The disk the services keep their configuration and databases on is low. As it \
            fills, a service stops starting again before its database stops being written.",
        remedy: "Free space on that disk. lemonfiber space shows what is on each.",
        household: fault,
    }
    /// Raised when that volume has so little left that a service may not start again.
    SERVICES_SPACE_CRITICAL = "STORAGE-12" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The disk the services keep their configuration and databases on is nearly \
            full. What runs goes on running, and a service that asks for free space as it \
            starts, as a media server does, stays away after its next restart. Nothing of it is \
            lost: it starts again once there is room.",
        remedy: "Free at least a few gigabytes on that disk before anything is restarted or \
            updated. lemonfiber space shows what is on each.",
        household: fault,
    }
}
