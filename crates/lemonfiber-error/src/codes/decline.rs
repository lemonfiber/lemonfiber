codes! {
    /// Raised when the decline service's key was used later than anything the
    /// service recorded doing with it.
    UNEXPLAINED = "DECLINE-1" {
        severity: Warning,
        status: 500,
        since: "0.17.0",
        meaning: "The decline service's key was used later than anything the service recorded \
            doing with it. That is either the service doing something it should not, or the key \
            in somebody else's hands. The message gives when it was used, and when the service \
            last recorded something, if it ever did.",
        remedy: "If nobody declined an invitation or had one run out then, rotate the key with \
            lemonfiber credentials --rotate <name>, whose name the message gives, and check \
            what the decline service is running.",
        household: fault,
    }
    /// Raised where a key of the decline service's may still work at a media server it does not
    /// act on any more.
    KEY_LEFT = "DECLINE-2" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "The decline service had a key at a media server it does not act on any more, \
            and that key is not known to be gone. It administers that whole server for whoever \
            holds it. The message names the server.",
        remedy: "Run lemonfiber seed while that server answers, which takes the key away. \
            Otherwise remove the key called lemonfiber-decline from that server's own list of \
            API keys, then say so with lemonfiber doctor --accept and the name of the finding.",
        household: fault,
    }
}
