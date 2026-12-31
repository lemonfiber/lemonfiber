codes! {
    /// Said where the stack holds no media server: there is nothing to make an account on.
    NO_MEDIA_SERVER = "INVITE-1" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "This stack has no media server, so there is no account to offer. An invitation \
            is an account somebody signs in to; without one there is nothing to invite them to.",
        remedy: "Add a media server to the stack and run setup.",
        household: fault,
    }
    /// Said where the admin credential was never recorded: nothing can be asked of the server.
    NO_CREDENTIAL = "INVITE-2" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The media server cannot be asked anything as its administrator: its own account \
            has not been set up yet, it is not running, or its adapter does not hold the key \
            lemonfiber asks it with.",
        remedy: "Run lemonfiber setup where its account was never made. Otherwise start the media \
            server with lemonfiber up, then run lemonfiber seed.",
        household: fault,
    }
    /// Said where this machine has no address the household could arrive at.
    ///
    /// An invitation is an address somebody else types. Sending one built from a default
    /// would be sending a link that opens nothing, which is worse than saying there is
    /// none: the operator would learn it had failed from whoever they invited.
    NOWHERE_TO_SEND = "INVITE-3" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "This machine has no address the household could arrive at. An invitation is an \
            address somebody else opens, and this machine answers to no name on the network and \
            has none written down.",
        remedy: "Record the address the household should use, with lemonfiber config set \
            HOUSEHOLD_HOST <address>.",
        household: fault,
    }
    /// Said where the invitation is for nobody: the name is blank, or only spaces.
    ///
    /// The media server refuses this too, in its own words, which are `400` and a link
    /// to the specification of that status. The operator asked for something reasonable
    /// and mistyped it, and is owed a sentence about the name rather than about HTTP.
    NOBODY_NAMED = "INVITE-4" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The invitation is for nobody — the name was blank. The name is what they will \
            sign in as, so a blank one is an account nobody could use.",
        remedy: "Give the name they will sign in as, as in lemonfiber invite ana.",
        household: fault,
    }
    /// Said where an invitation offered again could not be dated again, so its window is not
    /// real.
    ///
    /// The account is untouched and still theirs — what failed is the write that says when it
    /// was offered. Reported rather than glossed over because the message the operator is
    /// about to send promises a window, and this one would be counted from whenever the
    /// invitation was first made, which has already passed.
    WOULD_NOT_RENEW = "INVITE-5" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "An invitation offered again could not be dated again, so its window is not \
            real. Their account is still there as it was; what could not be written down is when \
            it was offered, which is what the window is counted from.",
        remedy: "Check the configuration directory can be written, then run this again.",
        household: fault,
    }
    /// Said where the media server would not say what libraries it holds.
    ///
    /// Refused rather than read as no libraries at all: a name matched against an empty
    /// list is a name that could not be found, and the operator would be told their library
    /// does not exist when what happened is that nobody could ask.
    NO_LIBRARIES_READ = "INVITE-6" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The media server would not say what libraries it holds, so nobody was invited. \
            Choosing what somebody may open starts by finding the libraries, and that read did \
            not answer.",
        remedy: "Check the media server is running, then run this again.",
        household: fault,
    }
    /// Said where no library goes by a name that was given.
    ///
    /// The ones there are, named: the fix is one word, and the words are already in hand.
    NO_SUCH_LIBRARY = "INVITE-7" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "No library goes by a name that was given, so nobody was invited. Libraries are \
            named the way the media server's own screens name them, though not necessarily in \
            the same capitalisation.",
        remedy: "Name a library the media server holds. The message lists the ones there are.",
        household: fault,
    }
    /// Said where what the account may watch could not be written on it.
    ///
    /// A new account is taken back rather than left open, so the offer is refused whole;
    /// an existing one keeps what it already had. Said as which of the two is now true,
    /// because an operator told only that something failed would not know whether an
    /// open account is standing somewhere.
    WOULD_NOT_ALLOW = "INVITE-8" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The media server would not set what the account may watch. A new account is \
            taken back rather than left open to every library, so there is no invitation to \
            send; an existing one is still there, and may watch what it did or what was chosen.",
        remedy: "Run this again with the same choices, or set them in the media server's own \
            settings.",
        household: fault,
    }
    /// Said where the offer could not be written down.
    ///
    /// An invitation runs out a set time after it is offered, and lemonfiber takes back only
    /// the ones it wrote down — so an offer that could not be written down is not made.
    UNRECORDED = "INVITE-9" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "When they were offered an account could not be written down, so it was not \
            offered. An invitation runs out a set time after it is offered, and lemonfiber takes \
            back only the ones it wrote down.",
        remedy: "Check the configuration directory can be written, then run this again.",
        household: fault,
    }
    /// Said where the account could not be made one its person can claim: switched on,
    /// and bounded against guessing at its password.
    UNGUARDED = "INVITE-10" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "The media server would not ready the account to be claimed. An account is \
            offered switched on, with a limit on wrong passwords, and the media server would not \
            write either.",
        remedy: "Check the media server is running, then run this again.",
        household: fault,
    }
    /// Said where the name given is the account that administers the media server.
    ///
    /// This is the account lemonfiber signs in as, and offering it would put a household
    /// member's limits on it.
    RUNS_THE_SERVER = "INVITE-11" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "The name given is the account that administers the media server, so it is not \
            one to offer. This is the account lemonfiber signs in as, and an invitation would \
            put a household member's limits on it.",
        remedy: "Invite the person under a name of their own.",
        household: fault,
    }
    /// Said where the media server the household watches from holds none of the accounts
    /// lemonfiber makes.
    ///
    /// An invitation there would be an account in another media server, and the address of
    /// one the household does not reach.
    SIGNS_IN_ITSELF = "INVITE-12" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "The media server the household watches from keeps its own accounts, so \
            nobody can be invited to it from here. Nothing was made. Accounts there already \
            are in another media server stay as they are.",
        remedy: "Have them make their account in that media server, or choose the media \
            server the invited accounts are in.",
        household: fault,
    }
    /// Said where nothing in the stack serves the page an invitation is answered on.
    UNANSWERABLE = "INVITE-13" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "Nothing in the stack serves the page somebody chooses their password on, so \
            whoever was invited could not get in. Nothing was made or reset.",
        remedy: "Install the decline service with lemonfiber plugin install decline, then run \
            this again.",
        household: fault,
    }
    /// Said where what serves the page an invitation is answered on does not answer.
    UNANSWERED = "INVITE-18" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "What serves the page somebody chooses their password on does not answer, so \
            whoever was invited could not get in. Nothing was made or reset.",
        remedy: "Start the decline service with lemonfiber up --service decline, then run this \
            again.",
        household: fault,
    }
    /// Said where a plugin the invitation needs speaks a contract from before personal links.
    BEFORE_LINKS = "INVITE-14" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A plugin an invitation needs is from before personal links, so nobody can be \
            invited or reset with it. Nothing was made or reset.",
        remedy: "Update the plugin with lemonfiber plugin update, naming it, then run this again.",
        household: fault,
    }
    /// Said where the page's unencrypted address only sends a browser on to one no phone trusts.
    SENT_ON = "INVITE-16" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The unencrypted address of the page somebody chooses their password on only \
            sends a browser on to another, whose certificate phones do not trust, so the link \
            would open for nobody. Nothing was made or reset.",
        remedy: "Give the proxy a certificate from a public authority for the household's \
            domain, or let it serve that address without sending browsers on. Then run this \
            again.",
        household: fault,
    }
    /// Said where it cannot be told whether somebody took up the invitation they have.
    NOT_TOLD = "INVITE-17" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "Whether somebody already took up their invitation could not be told, so they \
            were not invited again: that would give the account a new password and sign out \
            whoever is using it. Nothing was changed.",
        remedy: "Check the media server and the decline service are running, then run this \
            again, or give them a new way in with lemonfiber reissue and their name.",
        household: fault,
    }
    /// Said where the service that answers invitations did not take this one.
    NOT_HANDED_OVER = "INVITE-15" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The service that answers invitations did not take this one, so its link would \
            open nothing.",
        remedy: "Start the decline service with lemonfiber up --service decline, then run this \
            again.",
        household: fault,
    }
    /// Said where a one-time code was asked for an account a service outside the stack holds.
    NO_CODE_OUTSIDE = "INVITE-19" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A service outside the stack holds the household's accounts, so there is no \
            password here that a one-time code could stand in for. Nothing was made.",
        remedy: "Invite them without a code. They accept with the account they have there.",
        household: fault,
    }
    /// Said where the decline service's plugin cannot be told that an account is to be kept.
    BEFORE_KEEPING = "INVITE-21" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The plugin that answers invitations cannot be told that an account was there \
            before its invitation, and would remove it where nobody takes that up. Nothing was \
            made or reset.",
        remedy: "Update the plugin with lemonfiber plugin update, naming it, then run this again.",
        household: fault,
    }
    /// Said where this machine gives no randomness to draw a password from.
    UNDRAWN = "INVITE-20" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "This machine gave no random password to offer an account with. An invited \
            account holds a password nobody is told until somebody chooses their own, and one \
            that is not random could be guessed.",
        remedy: "Run this again.",
        household: fault,
    }
    /// Said where the media server does not hold what was chosen for the account being offered.
    LIMIT_NOT_HELD = "INVITE-22" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The media server took the libraries, the age limit or the choice for content \
            with no rating, and does not hold it, also after it was written once more, or it \
            could not be read back. No invitation was handed out, since it would open an account \
            that may watch more than was chosen.",
        remedy: "Run this again with the same choices.",
        household: fault,
    }
    /// Said where somebody of the name given is still being taken out of the household.
    REMOVAL_UNFINISHED = "INVITE-23" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "Somebody by that name was being taken out of the household, and that was not \
            finished: the request service may still hold their account. Nobody was invited, since \
            whoever is would be mixed up with them.",
        remedy: "Finish that removal with the command it names, then run this again.",
        household: fault,
    }
}
