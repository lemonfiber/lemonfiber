codes! {
    /// The cause of a refusal as `WISH-8` where the stack's description could not be read.
    STACK_UNREAD = "ASKING-1" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The stack's description could not be read, so nothing a member searched or \
            asked for reached the request service.",
        remedy: "Run lemonfiber doctor, and mend what it says about the stack's description.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where there is nowhere to keep the household's asks.
    KEPT_NOWHERE = "ASKING-2" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "lemonfiber has no configuration directory to keep the household's asks in, so \
            nothing was searched or asked for.",
        remedy: "Run lemonfiber setup, which makes the configuration directory.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the request service could not be reached as its
    /// owner.
    REQUESTS_UNREACHED = "ASKING-3" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service could not be reached as its owner, so nothing a member \
            searched or asked for reached it.",
        remedy: "Check the request service is running and that lemonfiber still holds its owner's \
            key, with lemonfiber status and lemonfiber seed.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the media server could not be reached.
    SERVER_UNREACHED = "ASKING-4" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The media server could not be reached, so who is asking could not be told from \
            the household.",
        remedy: "Check the media server is running with lemonfiber status.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the media server did not list the household.
    HOUSEHOLD_UNREAD = "ASKING-5" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The media server did not answer with the household's accounts, so who is asking \
            could not be found.",
        remedy: "Check the media server is running and has finished starting, with lemonfiber \
            status.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where a member's limits could not be read.
    LIMITS_UNREAD = "ASKING-6" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The media server did not say what the member may watch, so nothing could be \
            offered within their limits.",
        remedy: "Check the media server is running, and that the member's account there still \
            exists.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where what a member may still ask for could not be read.
    ALLOWANCE_UNREAD = "ASKING-7" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service did not say how much of their allowance the member has \
            used, so nothing was searched or asked for.",
        remedy: "Check the request service is running and has finished starting, with lemonfiber \
            status.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the request service did not answer a search.
    SEARCH_UNANSWERED = "ASKING-8" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service did not answer the member's search.",
        remedy: "Check the request service is running and reaches its catalogue, with lemonfiber \
            status.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the request service did not answer a title's
    /// lookup.
    LOOKUP_UNANSWERED = "ASKING-9" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service did not answer when a title was looked up, so it was not \
            asked for.",
        remedy: "Check the request service is running and reaches its catalogue, with lemonfiber \
            status.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the request service did not take an ask.
    ASK_UNTAKEN = "ASKING-10" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service did not take what the member asked for, so nothing was \
            asked.",
        remedy: "Check the request service is running, and read what it logged with lemonfiber \
            logs.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where an ask was neither approved nor held for approval.
    ASK_UNHELD = "ASKING-11" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service took the ask but neither approved it nor held it for a yes, \
            though the member's asks are approved on their own.",
        remedy: "Check the request service still approves the requests lemonfiber files as its \
            owner, then run lemonfiber seed.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where a member's account at the request service could not
    /// be linked.
    MEMBER_UNLINKED = "ASKING-12" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The request service did not link the member's account, or did not say which \
            account is theirs, so nothing was asked for them.",
        remedy: "Check the request service is running and still imports the household from the \
            media server, then run lemonfiber seed.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where an ask could not be written down.
    KEPT_UNWRITTEN = "ASKING-13" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "An ask could not be written down where lemonfiber keeps the household's asks, \
            so it was not filed.",
        remedy: "Check the disk lemonfiber's configuration is on has room and can be written to.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the curator for music or books did not answer.
    CURATOR_UNANSWERED = "ASKING-14" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The curator that fetches music or books did not answer the member's search or \
            ask.",
        remedy: "Check the curator is running and has finished starting, with lemonfiber status.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where a title's picture could not be reached.
    PICTURE_UNREACHED = "ASKING-15" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "A title's picture lies at an address that is not out on the internet, could not \
            be resolved, or did not answer, so it was not shown.",
        remedy: "Nothing needs doing where it happens now and then. Where it keeps happening, \
            check this machine reaches the internet.",
        household: fault,
    }
    /// The cause of a refusal as `WISH-8` where the host a picture lies at could not be noted
    /// in the account of what leaves this machine.
    HOST_UNNOTED = "ASKING-16" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The host a picture lies at could not be noted in the account of what leaves \
            this machine, so it was not fetched.",
        remedy: "Check the disk lemonfiber's configuration is on has room and can be written to.",
        household: fault,
    }
}
