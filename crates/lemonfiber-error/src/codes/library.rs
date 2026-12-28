codes! {
    /// Raised where the media server holds a series' episodes and answers no seasons for it.
    UNSEASONED = "LIBRARY-1" {
        severity: Warning,
        status: 500,
        since: "0.18.0",
        meaning: "The media server holds episodes for a series and answers that it has no \
            seasons, so the household sees the title and nothing to play under it. The \
            server's own records of the series have come apart from its seasons.",
        remedy: "Have the media server read the series afresh, by running \
            lemonfiber doctor --fix.",
        household: fault,
    }

    /// Raised where the household's requests do not reach the media server at the address they
    /// ask at, through the stream guard in front of it or at its own port.
    SHUT_OUT = "LIBRARY-2" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The media server runs, and every request at the address the household \
            uses fails before it gets there: the guard in front of it cannot reach it, is \
            not answered in time, does not know yet what to let through, or does not answer.",
        remedy: "Start the stack again with lemonfiber up, and read which of these it is \
            with lemonfiber doctor.",
        household: fault,
    }
}
