codes! {
    /// Raised where a cross-seed search was asked while the torrent client refuses the
    /// credential the tool holds for it.
    HALTED = "XSEED-1" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The torrent client does not take the credential the cross-seed tool holds \
            for it, so nothing is added until it does. A search now would add nothing, or add \
            it nowhere.",
        remedy: "Put the client's credential right, then run lemonfiber cross-seed prove; \
            searches start again once the proof sees it taken.",
        household: fault,
    }
    /// Raised where a cross-seed search was asked while the link directory and a source
    /// root are not on one filesystem.
    CROSS_DEVICE = "XSEED-2" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The directory the cross-seed tool links its matches into and a root it \
            searches are on different filesystems. A hardlink cannot cross them, and a copy \
            would double the disk, so no search is asked.",
        remedy: "Put the link directory on the filesystem the data is on. The message names \
            both paths.",
        household: fault,
    }
}
