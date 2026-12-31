codes! {
    /// A capability was named that no service in this stack provides.
    NO_SUCH_FILLER = "WIRE-1" {
        severity: Error,
        status: 404,
        since: "0.16.0",
        meaning: "There is no service by that name in this stack, so it cannot fill anything. \
            Nothing was changed.",
        remedy: "List the services with lemonfiber catalogue, then see what is wired with \
            lemonfiber wiring.",
        household: fault,
    }
    /// The service named cannot do the thing it was asked to fill.
    CANNOT_FILL = "WIRE-2" {
        severity: Error,
        status: 400,
        since: "0.16.0",
        meaning: "Two readings under one code. As an error: the service does not declare that \
            capability, and pointing everything that asked at it would point them at something \
            that cannot answer. As an advisory: the service already fills it, so nothing was \
            changed and nothing needed to be.",
        remedy: "See which services declare it with lemonfiber plugin capabilities, and what \
            is wired now with lemonfiber wiring.",
        household: fault,
    }
    /// Nothing in this stack asks for the capability, so a choice would change nothing.
    NOTHING_ASKS = "WIRE-3" {
        severity: Warning,
        status: 400,
        since: "0.16.0",
        meaning: "Nothing in this stack asks for that capability, so choosing who fills it would \
            record a setting no wiring reads. Nothing was changed.",
        remedy: "See what the stack does ask for with lemonfiber wiring.",
        household: fault,
    }
    /// The setting recording the choice could not be written.
    CHOICE_UNWRITABLE = "WIRE-4" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "Which service fills a capability is a setting, and there is no settings file \
            to record it in. Nothing was changed.",
        remedy: "Set this machine up first, with lemonfiber setup.",
        household: fault,
    }
    /// Raised when a choice answers an offer that was read against a wiring that has
    /// since moved.
    WIRING_MOVED = "WIRE-5" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The choice answers a reading of the wiring that has since moved, or what is \
            installed changed while the choice was being made. Agreeing to it now would be \
            agreeing to something nobody saw, so nothing was changed; the message names what \
            moved.",
        remedy: "Read the choice again, and answer the name it prints.",
        household: fault,
    }
    /// Raised when the reason given for a choice is longer than a reason may be, or
    /// holds a line break or another control character.
    UNREASONABLE = "WIRE-6" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The reason given for the choice cannot be recorded with it. A reason is read \
            on one line beside the choice it explains, so it may be at most 280 characters and \
            hold no line break or other control character. Nothing was changed.",
        remedy: "Say why in one shorter line, or make the choice with no reason.",
        household: fault,
    }
    /// Raised where the service chosen already fills the capability, so there is nothing
    /// to change.
    ALREADY_FILLS = "WIRE-7" {
        severity: Advisory,
        status: 400,
        since: "0.18.0",
        meaning: "The service asked for already fills the capability, so nothing was changed, \
            and nothing needed to be.",
        remedy: "Nothing to do. lemonfiber wiring lists what fills each capability.",
        household: fault,
    }
    /// Raised where a choice names what fills the egress guard while torrents run without
    /// a VPN.
    VPN_DECLINED = "WIRE-8" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "Torrents run without a VPN, as LEMONFIBER_VPN records, so nothing fills the \
            egress guard and a choice of what does would change nothing. Nothing was changed.",
        remedy: "Turn the VPN on first, with lemonfiber config set LEMONFIBER_VPN on, then \
            choose what fills it.",
        household: fault,
    }
    /// Raised where a curator is chosen while another curator files one of its media types
    /// and a media type it does not.
    MEDIA_SHARED = "WIRE-9" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A curator chosen stands in for every other curator filing only media it \
            files. Another curator files one of its media types and one it does not, so taking \
            that curator out would leave its other media with nothing filing them, and keeping \
            it would leave two curators on one root folder. Nothing was changed; the message \
            names that curator and both sets of media.",
        remedy: "Choose a curator that files every media type the other one files, or see \
            what files each with lemonfiber wiring.",
        household: fault,
    }
    /// Raised where a media server is chosen that would leave media the one filling media.serve
    /// serves with nothing to serve them to the household.
    MEDIA_UNSERVED = "WIRE-10" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The guarded door, and what plays from the stack, reach the one media server \
            chosen. The one filling it now serves a media type the one asked for does not, and \
            no other media server the household reaches by itself serves it, so the choice would \
            leave it with nothing to serve it. Nothing was changed; the message names both and \
            the media types.",
        remedy: "Choose a media server that serves every media type the other one serves, or \
            install one that serves the rest first. One serving only music, books, comics, \
            audiobooks or podcasts runs beside the one chosen and needs no choice.",
        household: fault,
    }
    /// Raised where a choice changes what a stream guard enforces while several could be it
    /// and none is chosen.
    UNGUARDED = "WIRE-11" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The media server chosen, for watching or for signing in, is part of what the \
            guard in front of it enforces. Several services could be that guard and none is \
            chosen, so none would be told of the change. Nothing was changed; the message names \
            each.",
        remedy: "Choose the guard with the command the message gives, then make this choice \
            again.",
        household: fault,
    }
}
