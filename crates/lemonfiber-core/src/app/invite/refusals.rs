//! How an invitation is refused, and what each refusal tells the operator to do.
//!
//! Apart from the errand because they are about the operator rather than about the
//! account: which refusal they meet, the words they read it in, and what they can do next.
//! Together because that last part is the half worth reading side by side — a refusal an
//! operator cannot act on has only told them to give up.

/// Said where the stack holds no media server: there is nothing to make an account on.
pub(crate) fn no_media_server() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NO_MEDIA_SERVER,
        "this stack has no media server, so there is no account to offer",
        "An invitation is an account on the media server; without one there is nothing \
         for somebody to sign in to",
        crate::error::Remedy::new("Add a media server to the stack and run setup"),
    )
}

/// Said where the media server chosen signs the household in itself, so there is no account
/// an invitation could be for.
pub(crate) fn signs_in_itself(itself: &crate::model::SignsInItself) -> crate::error::Problem {
    let make = crate::error::Remedy::new("Have them make their account in that media server");
    crate::error::Problem::new(
        crate::error::codes::invite::SIGNS_IN_ITSELF,
        "nobody can be invited to the media server chosen here",
        itself.said.clone(),
        match &itself.address {
            Some(address) => make.with_detail(address),
            None => make,
        },
    )
    .or_try(
        crate::error::Remedy::new("Or choose the media server the invited accounts are in")
            .with_detail("lemonfiber wiring"),
    )
}

/// Said where the invitation is for nobody: the name is blank, or only spaces.
///
/// The media server refuses this too, in its own words, which are `400` and a link
/// to the specification of that status. The operator asked for something reasonable
/// and mistyped it, and is owed a sentence about the name rather than about HTTP.
pub(crate) fn nobody_named() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NOBODY_NAMED,
        "an invitation needs somebody to be for",
        "The name is what they will sign in as, so a blank one is an account nobody \
         could use",
        crate::error::Remedy::new("Give the name they will sign in as")
            .with_detail("lemonfiber invite ana"),
    )
}

/// Said where this machine has no address the household could arrive at.
///
/// An invitation is an address somebody else types. Sending one built from a default
/// would be sending a link that opens nothing, which is worse than saying there is
/// none: the operator would learn it had failed from whoever they invited.
pub(crate) fn nowhere_to_send() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NOWHERE_TO_SEND,
        "this machine has no address the household could arrive at",
        "An invitation is an address somebody else opens, and this machine answers to \
         no name on the network and has none written down",
        crate::error::Remedy::new("Record the address the household should use").with_detail(
            format!(
                "lemonfiber settings set {}=<address>",
                crate::config::HOUSEHOLD_HOST_SETTING
            ),
        ),
    )
}

/// Said where it cannot be told whether somebody took up the invitation they have.
///
/// Offering it again would give the account a new password and put them out of it, so that is
/// left to the operator to ask for by its own name.
pub(crate) fn not_told(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NOT_TOLD,
        format!("whether {name} already took up their invitation could not be told"),
        "Nothing was changed. Offering it again would give the account a new password and sign \
         out whoever is using it",
        crate::error::Remedy::new(
            "Check the media server and the decline service are running, then run this again",
        )
        .with_detail("lemonfiber status"),
    )
    .or_try(
        crate::error::Remedy::new("Or give them a new way in all the same")
            .with_detail(crate::commands::reissue(name)),
    )
}

/// Said where a one-time code was asked for an account that is held at `host`.
pub(crate) fn no_code_outside(host: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NO_CODE_OUTSIDE,
        format!("no one-time code can be given: the household's accounts are held at {host}"),
        "Nothing was made. A code stands in for a password here, and theirs is the one of the \
         account they have there",
        crate::error::Remedy::new("Invite them without a code"),
    )
}

/// Said where an invitation offered again could not be dated again, so its window is not
/// real.
///
/// The account is untouched and still theirs — what failed is the write that says when it
/// was offered. Reported rather than glossed over because the message the operator is
/// about to send promises a window, and this one would be counted from whenever the
/// invitation was first made, which has already passed.
pub(crate) fn would_not_renew(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::WOULD_NOT_RENEW,
        format!("{name}'s invitation could not be offered again"),
        "Their account is still there as it was; what could not be written down is when it \
         was offered, which is what the window is counted from",
        crate::error::Remedy::new(
            "Check the configuration directory can be written, then run this again",
        ),
    )
}

/// Said where the name given is the account that administers the media server.
///
/// This is the account lemonfiber signs in as, and offering it would put a household
/// member's limits on it.
pub(crate) fn runs_the_server(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::RUNS_THE_SERVER,
        format!("{name} administers the media server, so it is not an account to offer"),
        "This is the account lemonfiber signs in as, and an invitation would put a \
         household member's limits on it",
        crate::error::Remedy::new("Invite the person under a name of their own"),
    )
}

/// Said where `gone`, who had the name somebody is invited under, was not taken out of the
/// household whole, `finishing` being the command that does so.
pub(crate) fn still_going(gone: &str, finishing: String) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::REMOVAL_UNFINISHED,
        format!("taking {gone} out of the household was not finished, so nobody was invited"),
        "The request service may still hold their account, and whoever is invited under that name \
         would be mixed up with them",
        crate::error::Remedy::new("Finish it, then run this again").with_detail(finishing),
    )
}

/// Said where the admin credential was never recorded: nothing can be asked of the server.
pub(crate) fn no_credential() -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NO_CREDENTIAL,
        "the media server's own account has not been set up yet",
        "Making somebody else an account is done as the administrator, and this machine \
         has not recorded one",
        crate::error::Remedy::new("Run setup so the media server's account is made and recorded")
            .with_detail("lemonfiber setup"),
    )
}

/// Said where `name`, the media server filed as `id`, holds an account lemonfiber recorded and
/// cannot be asked anything.
pub(crate) fn silent(name: &str, id: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::NO_CREDENTIAL,
        format!("{name} cannot be asked anything now"),
        "Everybody's account is on it. It is not running, or its adapter does not hold the key \
         lemonfiber asks it with",
        crate::error::Remedy::new("Start it, then run this again")
            .with_detail(format!("lemonfiber up --service {id}")),
    )
    .or_try(
        crate::error::Remedy::new("Where it is running, connect the stack again")
            .with_detail("lemonfiber seed"),
    )
}
