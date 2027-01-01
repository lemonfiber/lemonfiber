codes! {
    /// Said where the media server will not say who holds an account.
    UNREADABLE = "REISSUE-1" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The media server would not say who holds an account, so nothing was reset. \
            A reset starts by finding the account, and that read did not answer.",
        remedy: "Check the media server is running, then run this again.",
        household: fault,
    }
    /// Said where nobody by that name is in the household.
    NOBODY_HERE = "REISSUE-2" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "Nobody by that name is in this household. Nothing was reset — the name has to \
            match an account the media server holds, though not its capitalisation.",
        remedy: "Run lemonfiber household to see who is here.",
        household: fault,
    }
    /// Said where the account named is the one lemonfiber signs in as.
    RUNS_THE_SERVER = "REISSUE-3" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The account named is the one lemonfiber signs in to the media server as. \
            Nothing was reset: a password lemonfiber does not hold would leave it nothing to \
            sign in with.",
        remedy: "Run lemonfiber credentials to see which one is its password, and replace that one \
            with --rotate.",
        household: fault,
    }
    /// Said where the media server would not finish a reset.
    WOULD_NOT_REISSUE = "REISSUE-4" {
        severity: Error,
        status: 500,
        since: "0.11.0",
        meaning: "The media server did not finish resetting that password. The one they had may \
            have stopped working, and nobody was told another one. The message says when \
            lemonfiber takes the account back unless the reset is finished first.",
        remedy: "Check the media server is running, then run this again, which finishes it.",
        household: fault,
    }
    /// Said where another administrator's reset was asked for anywhere but at the command line.
    AT_THE_TERMINAL = "REISSUE-5" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The account named administers the media server, so its person gets no link: \
            whoever held it would become an administrator. Nothing was reset. A new password is \
            shown once on the command line instead, where nothing keeps it.",
        remedy: "Run lemonfiber reissue and their name on the machine lemonfiber runs on.",
        household: fault,
    }
    /// Said where the media server would not finish the reset of another administrator.
    WOULD_NOT_RESET = "REISSUE-6" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The media server did not finish resetting another administrator of it. They \
            may be no administrator until it is finished, and nobody was told a new password.",
        remedy: "Check the media server is running, then run lemonfiber reissue and their name \
            again, which finishes it and gives them that right back.",
        household: fault,
    }
    /// Said where a device is lost, no new way in could be made and the account was switched off.
    SWITCHED_OFF = "REISSUE-7" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A device of theirs is lost and no new way in could be made, so their account \
            was switched off: nobody gets in with it, the lost device included.",
        remedy: "Put right what is named beside it, then run lemonfiber reissue with their name, \
            --lost and --confirm again, which switches the account on with a new way in.",
        household: fault,
    }
    /// Said where a device is lost, no new way in could be made and the account is on still.
    STILL_ON = "REISSUE-8" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A device of theirs is lost, no new way in could be made, and their account is \
            switched on still. What is said beside it names where the lost device was signed out \
            and where it may still be signed in.",
        remedy: "Check the media server is running, then run lemonfiber reissue with their name, \
            --lost and --confirm again on the machine lemonfiber runs on.",
        household: fault,
    }
    /// Said where a service outside the stack holds the account named, and its password.
    HELD_OUTSIDE = "REISSUE-9" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A service outside the stack holds that account and its password, so that \
            is where it is changed. Nothing was reset.",
        remedy: "Have it changed at that service, or take them out of the household with \
            lemonfiber remove and their name.",
        household: fault,
    }
    /// Said where a device is lost whose person signs in with an account held outside the stack.
    SHARE_STAYS = "REISSUE-10" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "A service outside the stack holds the account the lost device is signed in to, \
            and nothing here signs it out there. While the media server is shared with that \
            account, whoever has the device can go on watching. What is said beside it names \
            what became of their sessions at lemonfiber and at the request service.",
        remedy: "Have the device signed out at that service, or take them out of the household \
            with lemonfiber remove and their name.",
        household: fault,
    }
    /// Said where somebody switched off administers the media server still.
    STILL_ADMINISTERS = "REISSUE-11" {
        severity: Error,
        status: 500,
        since: "0.20.0",
        meaning: "The account named is switched off and administers the media server still. \
            Nothing was reset: a new way in would let them administer it again, and lemonfiber \
            cannot tell whether they are meant to.",
        remedy: "If they are not to administer it any more, switch the account on and take that \
            right away on the media server's own page, in one save where that page allows it, \
            then reset them straight away. If you switched them off yourself and want them \
            back as an administrator, switch the account on there first, then reset them. If \
            wrong passwords made the media server lock the account, switching it on there ends \
            that lock.",
        household: fault,
    }
}
