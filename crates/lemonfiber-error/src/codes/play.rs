codes! {
    /// Said where the title named is not something the media server could hold.
    NOT_AN_ITEM = "PLAY-1" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "That does not name anything the media server holds. A title is named by the \
            identifier the shelf lists it under, which is thirty-two letters and digits.",
        remedy: "Name a title by the id the shelf answered with.",
        household: {
            said: "That isn't a title the house holds.",
            remedy: "Choose a title from your shelf.",
        },
    }
    /// Said where the title is not one this member may watch, or is not there at all.
    NOT_ON_THEIR_SHELF = "PLAY-2" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "That title is not on this member's shelf. Either the household does not hold \
            it, or it is outside what this member may watch, and the two are answered alike.",
        remedy: "Choose a title from the shelf this member is shown.",
        household: {
            said: "That title isn't on your shelf.",
            remedy: "Choose a title from your shelf.",
        },
    }
    /// Said where what names a member's device is not a device id.
    NOT_A_DEVICE = "PLAY-3" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "That does not name a device. A player names the device it plays on with an \
            id it chose once and keeps: eight to sixty-four letters, digits and dashes.",
        remedy: "Send the id the player keeps for this device.",
        household: {
            said: "The house didn't recognise this device.",
            remedy: "Try again, and tell whoever runs the house if it keeps happening.",
        },
    }
    /// Said where there is no media server to play from, or it was never set up.
    NOTHING_TO_PLAY_FROM = "PLAY-4" {
        severity: Error,
        status: 503,
        since: "0.18.0",
        meaning: "There is no media server to play from, or its own account was never \
            recorded, so nothing can be asked of it for a member.",
        remedy: "Add a media server to the stack and run lemonfiber setup.",
        household: {
            said: "This house isn't set up for watching yet.",
            remedy: "Ask whoever runs the house about it.",
        },
    }
    /// Said where the media server would not answer for a member.
    SERVER_SILENT = "PLAY-5" {
        severity: Error,
        status: 502,
        since: "0.18.0",
        meaning: "The media server did not answer, so nothing was read or recorded for this \
            member. Nothing was changed.",
        remedy: "Check the media server is running with lemonfiber status, then ask again.",
        household: {
            said: "Your library isn't working right now, and whoever runs the house has been told. \
                Nothing was changed.",
            remedy: "Try again a little later.",
        },
    }
    /// Said where nobody is named for something only a member can be.
    NOBODY_NAMED = "PLAY-6" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "Nobody was named. A grant and a player's progress are a member's own, so \
            they are given for somebody in the household.",
        remedy: "Name the member, as the household lists them.",
        household: fault,
    }
    /// Said where the member named is not somebody in the household.
    NOT_IN_THE_HOUSEHOLD = "PLAY-7" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "Nobody in this household is known by that, so there is nobody to grant or \
            to record progress for.",
        remedy: "Name somebody the household lists, by their name or their id.",
        household: fault,
    }
    /// Said where the media server will not sign a device in by code.
    SIGNS_NO_DEVICE_IN = "PLAY-8" {
        severity: Error,
        status: 503,
        since: "0.18.0",
        meaning: "The media server has signing devices in by code turned off, so no session \
            can be opened for the member's device without their password. Nothing was changed.",
        remedy: "Turn Quick Connect on in the media server's dashboard, then grant again.",
        household: {
            said: "This device can't be signed in with a code right now.",
            remedy: "Ask whoever runs the house about it.",
        },
    }
    /// Said where a title on the member's shelf has no picture of the kind asked for.
    NO_SUCH_PICTURE = "PLAY-9" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "That title has no picture of that kind the media server serves as an image of \
            at most two megabytes, so there is nothing to show.",
        remedy: "Draw the title by its name where it has no picture.",
        household: {
            said: "That title has no picture to show.",
            remedy: "You can still choose it by its name.",
        },
    }
    /// Said where the member's own account may not watch live TV, or the server has none.
    NO_LIVE_TV = "PLAY-10" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "There is no live TV for this member. Either their account may not watch it, \
            or the media server has none, so no channel was opened.",
        remedy: "Ask whoever looks after the household to let this member watch live TV.",
        household: {
            said: "There is no live TV for you here.",
            remedy: "Ask whoever runs the house to let you watch live TV.",
        },
    }
    /// Said where the live stream named is not one the core opened for this member.
    NOT_THEIR_STREAM = "PLAY-11" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "That live stream is not one opened for this member, or it has already \
            closed, so there is nothing to renew or stop.",
        remedy: "Choose the channel again to open it anew.",
        household: {
            said: "That channel has already closed.",
            remedy: "Choose the channel again.",
        },
    }
    /// Said where the pass handed back does not open for this member and title.
    NOT_THEIR_PASS = "PLAY-12" {
        severity: Error,
        status: 403,
        since: "0.18.0",
        meaning: "That pass is not this member's for this title, so no new one was made \
            from it.",
        remedy: "Choose the title again to start playing it anew.",
        household: {
            said: "That can't be played from here any more.",
            remedy: "Choose it again to start playing.",
        },
    }
    /// Said where the media server named an item by something that is not an item id.
    MISNAMED = "PLAY-13" {
        severity: Warning,
        status: 502,
        since: "0.18.0",
        meaning: "The media server named this item by something that is not an item id, so no \
            location is built for it and nothing about it is served through the front door.",
        remedy: "Check the media server with lemonfiber doctor, and update its plugin if it \
            keeps happening.",
        household: fault,
    }
    /// Said where the media server would not say where it serves each title, or said it in a
    /// way the front door cannot hold it to.
    UNDECLARED = "PLAY-14" {
        severity: Warning,
        status: 502,
        since: "0.18.0",
        meaning: "The media server would not say where it serves each title, or declared it in \
            a way the front door cannot hold it to, so nothing is located at the front door.",
        remedy: "Check the media server is running with lemonfiber status, then read the shelf \
            again.",
        household: fault,
    }
    /// Said where the front door has no certificate to present: no stack directory, none
    /// made yet, or one that cannot be read.
    DOOR_UNREADY = "PLAY-15" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The front door has no certificate to present, so nothing can be pinned to it \
            and nothing is served through it. Its certificate is made when the stack starts.",
        remedy: "Start the stack with lemonfiber up, and run lemonfiber doctor if it says this \
            again.",
        household: fault,
    }
    /// Said where the address the household reaches this machine at is not known.
    NO_HOUSEHOLD_ADDRESS = "PLAY-16" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The address the household reaches this machine at is not known, so nothing \
            can be located at its front door.",
        remedy: "Record the address the household reaches this machine at, and every title says \
            where it is served.",
        household: fault,
    }
    /// Said where the pass service has no key to issue a pass with, no pass could be sealed,
    /// or a renewal could not be told to it.
    PASSLESS = "PLAY-17" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "The pass service could not issue, seal or renew a pass, so nothing is located \
            at the front door for this. Its key is made when the stack starts with a guard in \
            front of the media server.",
        remedy: "Start the stack with lemonfiber up, check the project directory can be \
            written, and run lemonfiber doctor if it says this again.",
        household: fault,
    }
    /// Said where the paths the media server answered or declared do not stay on the front
    /// door once an item is filled in, or no declared path covers them.
    UNPLACED = "PLAY-18" {
        severity: Warning,
        status: 502,
        since: "0.18.0",
        meaning: "The paths the media server answered or declared do not stay on the front \
            door's address once the item is filled in, or none of the paths it declared covers \
            them, so nothing is located at the front door for it.",
        remedy: "Update the media server's plugin, then read the shelf again.",
        household: fault,
    }
    /// Said where no proxy fronts the household's services, or the guard publishes no route
    /// a browser reaches it at.
    NO_BROWSER_ROUTE = "PLAY-19" {
        severity: Warning,
        status: 503,
        since: "0.18.0",
        meaning: "A browser has no address with a certificate it trusts to play from: no proxy \
            fronts the household's services, the guard in front of the media server publishes \
            no route, or no domain is configured for the household's proxy.",
        remedy: "Install the household's proxy and set the household's domain, and every \
            title plays in a browser.",
        household: fault,
    }
    /// Said where a member names a subtitle's language by something that is not an ISO
    /// 639-1 code.
    NOT_A_LANGUAGE = "PLAY-20" {
        severity: Error,
        status: 400,
        since: "0.19.2",
        meaning: "That does not name a language. A subtitle's language is named by its ISO \
            639-1 code, two lowercase letters.",
        remedy: "Name the language by its ISO 639-1 code.",
        household: {
            said: "That isn't a language the house knows.",
            remedy: "Choose a language from the ones the title offers.",
        },
    }
    /// Said where a member's flag of a subtitle cannot be acted on.
    UNFLAGGED = "PLAY-21" {
        severity: Error,
        status: 409,
        since: "0.19.2",
        meaning: "The subtitle was not flagged: the media server or every curator the \
            subtitle finder watches answers no catalogue reference for the title, the finder \
            does not answer watching the curator holding it, or the finder refused the flag \
            or cannot act on one episode. The member is told none of this.",
        remedy: "Read where the subtitle finder stands with lemonfiber subtitles show, and \
            update the media server's, the curator's or the finder's plugin where it answers \
            no catalogue reference or cannot act on one episode.",
        household: {
            said: "That subtitle can't be flagged right now.",
            remedy: "Try again later, and tell whoever runs the house if it keeps happening.",
        },
    }
    /// Said where the code a member typed approved no device.
    CODE_NOT_APPROVED = "PLAY-22" {
        severity: Error,
        status: 409,
        since: "0.19.2",
        meaning: "The media server approved no device with that code: it holds no such code or \
            the code lapsed, or, where the server tells it apart from its own failure, the code \
            was approved already. Which of these it was is not said.",
        remedy: "Show a new code on the device and type it as the device shows it.",
        household: {
            said: "That code didn't let a device in.",
            remedy: "Show a new code on the device and type it again.",
        },
    }
    /// Said where the media server cannot approve a code another device shows.
    CANNOT_APPROVE = "PLAY-23" {
        severity: Error,
        status: 503,
        since: "0.19.2",
        meaning: "The media server's plugin cannot approve a code another device shows, so a \
            member cannot let a device in this way. Nothing was changed.",
        remedy: "Sign the device in on the media server itself, or install a media server \
            plugin that approves codes devices show.",
        household: {
            said: "Devices can't be let in with a code here.",
            remedy: "Ask whoever runs the house about it.",
        },
    }
    /// Said where a member has typed as many codes as they may for now.
    TOO_MANY_APPROVALS = "PLAY-24" {
        severity: Warning,
        status: 429,
        since: "0.19.2",
        meaning: "This member has asked to approve as many device codes as they may for now, \
            so this code was not tried. The message says how long is left, and so does the \
            answer's Retry-After header.",
        remedy: "Wait as long as it says, then type the code again.",
        household: {
            said: "Too many codes were tried, so the house is waiting a while.",
            remedy: "Wait a little, then try the code again.",
        },
    }
    /// Said to a member while another media server takes the place of the one before it.
    NOBODY_WATCHES_NOW = "PLAY-25" {
        severity: Warning,
        status: 503,
        since: "0.20.0",
        meaning: "The media server is being changed for another, so nobody can watch or sign in \
            through lemonfiber until that is finished. Nothing was asked of either server.",
        remedy: "See what it waits for with lemonfiber media-server.",
        household: {
            said: "Nobody can watch right now, because the house is being worked on.",
            remedy: "Try again a little later.",
        },
    }
}
