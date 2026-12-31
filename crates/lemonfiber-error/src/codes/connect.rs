codes! {
    /// Said where what was given is no address of a server.
    NOT_AN_ADDRESS = "CONNECT-1" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "What was given is not the address of a server: an address starts with http:// \
            or https:// and holds no name, password, question mark or #. Nothing was changed.",
        remedy: "Give the address you open your server at in a browser.",
        household: fault,
    }
    /// Said where the address given names a computer to itself alone.
    THIS_COMPUTER_ALONE = "CONNECT-2" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The address given, like localhost, means a computer only to that computer \
            itself, so neither the stack nor another device at home would reach the server at it. \
            Nothing was changed.",
        remedy: "Give the address other devices at home open your server at.",
        household: fault,
    }
    /// Said where a server of the operator's own did not answer.
    UNREACHED = "CONNECT-3" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your own server did not answer from one of the places it has to: the computer \
            lemonfiber runs on, inside the stack, or the address your household opens. The \
            message says which. Nothing was changed.",
        remedy: "Check that it is on and answers other devices, then connect again.",
        household: fault,
    }
    /// Said where what answers does not say who it is as such a server does.
    NOT_SUCH_A_SERVER = "CONNECT-4" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Something answered at that address, and not as a server of this kind says who \
            it is. Nothing was changed.",
        remedy: "Give the address of the server itself, as it opens in a browser.",
        household: fault,
    }
    /// Said where a server presents a certificate nobody vouches for or agreed to.
    CERTIFICATE_UNKNOWN = "CONNECT-5" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your server presents a certificate no public authority vouches for, and nobody \
            agreed to it. Nothing was sent to it.",
        remedy: "Compare the SHA-256 in the message with the certificate on your server, and \
            connect again naming it only if they are the same.",
        household: fault,
    }
    /// Said where not one and the same server answers from each place.
    NOT_ONE_SERVER = "CONNECT-6" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Different servers answered from the computer lemonfiber runs on, \
            from inside the stack or at the \
            address your household opens. Nothing was changed.",
        remedy: "Give an address that opens the same server on every device at home.",
        household: fault,
    }
    /// Said where a server's release is older than the oldest it is connected at.
    RELEASE_TOO_OLD = "CONNECT-7" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your server runs a version older than the oldest that can be connected. Nothing \
            was changed.",
        remedy: "Update it to at least the version in the message, then connect again.",
        household: fault,
    }
    /// Said where a server's release is one this build was not proved with.
    RELEASE_UNPROVEN = "CONNECT-8" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your server runs a version this version of lemonfiber was not tried with. \
            Nothing was changed.",
        remedy: "Update lemonfiber, then connect again.",
        household: fault,
    }
    /// Said where a server on another machine would be reached in the clear.
    UNENCRYPTED = "CONNECT-9" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your server is on another computer and its address is not encrypted, so \
            anybody on the network between could read an administrator's sign-in. Nothing was \
            changed.",
        remedy: "Give your server a certificate and connect it at its https address.",
        household: fault,
    }
    /// Said where what was given is not the SHA-256 of a certificate.
    NOT_A_DIGEST = "CONNECT-10" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "What was given is not the SHA-256 of a certificate. Nothing was changed.",
        remedy: "Copy it whole from the message that asked you to compare it.",
        household: fault,
    }
    /// Said where nothing here can be a server of the operator's own.
    OWN_SERVER_NOT_OFFERED = "CONNECT-11" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The media server in this stack cannot be one you run yourself. Nothing was changed.",
        remedy: "Run lemonfiber wiring to see which media server the stack uses.",
        household: fault,
    }
    /// Said where the filler a server is connected through could not be asked.
    FILLER_SILENT = "CONNECT-12" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The part of the stack a server of your own is connected through did not do what it was \
            asked.",
        remedy: "Start the stack, then do this again.",
        household: fault,
    }
    /// Said where a server of the operator's own is connected already.
    ALREADY_CONNECTED = "CONNECT-13" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A media server of your own is connected already. Nothing was changed.",
        remedy: "Run lemonfiber media-server to see how it stands.",
        household: fault,
    }
    /// Said where no server of the operator's own is connected.
    NOT_CONNECTED = "CONNECT-14" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "No media server of your own is connected. Nothing was changed.",
        remedy: "Connect yours with lemonfiber media-server connect and its address.",
        household: fault,
    }
    /// Said where the stack would not start with the server in its place.
    NOT_STANDING = "CONNECT-15" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The stack could not be started again with your own server in it. Nothing was made at \
            your server.",
        remedy: "Run lemonfiber doctor to see what is wrong.",
        household: fault,
    }
    /// Said where every name lemonfiber's own account could have there is taken.
    NAMES_TAKEN = "CONNECT-16" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Every name lemonfiber would give its own account at your server is taken. Those accounts \
            were left as they are.",
        remedy: "Remove the ones a connection you ended left behind, then do this again.",
        household: fault,
    }
    /// Said where this machine gives nothing random to make a password from.
    NO_RANDOMNESS = "CONNECT-17" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "This computer gave nothing random to make a password from. Nothing was changed.",
        remedy: "Do this again; if it keeps failing, restart the computer lemonfiber runs on.",
        household: fault,
    }
    /// Said where an answer names an offer that no longer stands.
    CONNECTION_OFFER_MOVED = "CONNECT-18" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The answer names another offer than the one that stands now. Nothing was changed.",
        remedy: "Read the offer again, and answer the name it prints.",
        household: fault,
    }
    /// Said where the server's own first setup was never done.
    OWN_SERVER_NOT_SET_UP = "CONNECT-19" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "That server was never set up, so nobody can let lemonfiber in. Nothing was made \
            there.",
        remedy: "Open it and finish its own setup, then do this again.",
        household: fault,
    }
    /// Said where the connected server does not answer, so nothing can be taken out of it.
    NOT_ANSWERING_TO_LEAVE = "CONNECT-20" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your own media server does not answer, so what lemonfiber made there cannot be \
            taken out. Nothing was changed.",
        remedy: "Do this again once the server answers, or forget the connection with --forget.",
        household: fault,
    }
    /// Said where somebody named to be removed has no account lemonfiber made there.
    NOT_MADE_FOR = "CONNECT-21" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "lemonfiber made no account there for somebody who was named. Nothing was \
            changed.",
        remedy: "Run lemonfiber media-server disconnect to see whose accounts can go.",
        household: fault,
    }
    /// Said where the address given opens the media server lemonfiber runs.
    OUR_OWN = "CONNECT-22" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "The address opens the media server lemonfiber already runs, or your own \
            through lemonfiber itself. Nothing was changed.",
        remedy: "Give the address your own media server itself answers at.",
        household: fault,
    }
    /// Said where the request service is set up with another media server, or does not say.
    REQUESTS_IN_USE = "CONNECT-23" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The request service is already set up with another media server, or did not \
            say whether it is. Nothing was changed.",
        remedy: "Start the request service and try again, or keep the media server you have.",
        household: fault,
    }
    /// Said where the engine will not set what the program in front of the server needs.
    ENGINE_REFUSES = "CONNECT-24" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Docker on the computer lemonfiber runs on refuses a network setting that the \
            program in front of your own server needs. Nothing was changed.",
        remedy: "Update Docker and that computer, then connect again.",
        household: fault,
    }
    /// Said where what was given is no path a server could know a folder under.
    NOT_A_FOLDER = "CONNECT-25" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "What was given is not a whole path your own server could know lemonfiber's \
            media folder under. Nothing was changed.",
        remedy: "Give the path your server itself shows for that folder, such as /media.",
        household: fault,
    }
    /// Raised where the operator's own server does not see a media folder of the stack.
    FOLDER_NOT_SEEN = "CONNECT-26" {
        severity: Warning,
        status: 500,
        since: "0.20.0",
        meaning: "Your own media server does not see a file that is in one of lemonfiber's media \
            folders, at the path it was asked about. What lemonfiber puts there does not show up \
            on that server.",
        remedy: "Where your server knows the folder under another path, say which with \
            lemonfiber media-server folder. Otherwise give your server the folder.",
        household: fault,
    }
    /// Said where the request service starts over and that was not agreed to.
    START_OVER_UNAGREED = "CONNECT-27" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "This makes the request service start over, and that was not agreed to. \
            Nothing was changed.",
        remedy: "Agree to it beside the offer, or leave the media server as it is.",
        household: fault,
    }
    /// Said where a start over was agreed to and nothing starts over.
    NOTHING_STARTS_OVER = "CONNECT-28" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "It was agreed that the request service starts over, and nothing here does. \
            Nothing was changed.",
        remedy: "Read the offer again, and answer it as it stands.",
        household: fault,
    }
    /// Said where the request service could not be backed up, emptied or started again.
    NOT_STARTED_OVER = "CONNECT-29" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The request service could not be backed up, emptied or set up again. The message \
            says what it holds now and where a backup of the rest is.",
        remedy: "Put right what the message names, and do this again.",
        household: fault,
    }
    /// Said where the server answers and something lemonfiber made there could not be taken out.
    THERE_STILL = "CONNECT-30" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your own media server answers, and something lemonfiber made there could not be \
            taken out yet. The connection stays until it is.",
        remedy: "Wire the stack again, which tries again, or end the connection with --forget and \
            take out by hand what the message names.",
        household: fault,
    }
    /// Said where a service beside the media server holds its credential and cannot be told to
    /// let go of it.
    CREDENTIAL_BESIDE = "CONNECT-31" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service in the stack holds a credential of the media server lemonfiber runs, and \
            could not be told to let go of it, so it would send it to yours. Nothing was changed.",
        remedy: "Do what the message names, and connect again.",
        household: fault,
    }
    /// Said where the operator's own server is left and the one lemonfiber runs does not answer in
    /// its place yet.
    OURS_NOT_BACK = "CONNECT-32" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Your own media server is left, and the one lemonfiber runs does not answer in its \
            place yet. What is left to do is done once it does.",
        remedy: "Wait for it to finish starting, then run lemonfiber media-server disconnect again.",
        household: fault,
    }
    /// Said where the decline service cannot be told whose locks it may take over.
    DECLINE_TOO_OLD = "CONNECT-33" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The service that handles invitations is too old to be told which accounts on your \
            own media server are lemonfiber's, so it would change others. Nothing was changed.",
        remedy: "Update the plugin the message names, and connect again.",
        household: fault,
    }
}
