//! Why the operator's own server cannot be left, or the one lemonfiber runs does not take its
//! place again yet.

use super::{cut, LONGEST_SAID, UNCHANGED};
use crate::error::codes::connect;
use crate::error::{Problem, Remedy};
use crate::model::ConnectionLeft;

/// The refusal to leave the server called `name` while it does not answer, `made` being what
/// lemonfiber made there.
pub(crate) fn not_answering_to_leave(name: &str, made: &[String]) -> Problem {
    Problem::new(
        connect::NOT_ANSWERING_TO_LEAVE,
        format!("{name} does not answer, so nothing can be taken out of it now"),
        format!(
            "lemonfiber made these there: {}. {UNCHANGED}",
            made.join(", ")
        ),
        Remedy::new("Do this again once the server answers"),
    )
    .or_try(
        Remedy::new("Or forget the connection, and remove those there yourself")
            .with_detail("lemonfiber media-server disconnect --forget"),
    )
}

/// The refusal to leave while the request service, called `name`, knows the people of the
/// server that is left and cannot start over.
pub(crate) fn requests_would_stay(name: &str) -> Problem {
    Problem::new(
        connect::REQUESTS_IN_USE,
        format!("{name} knows the people of your own server, and cannot start over"),
        format!("Nobody could sign in to it once your server is left. {UNCHANGED}"),
        Remedy::new(
            "Remove it, or have another request service take its place, then do this again",
        )
        .with_detail("lemonfiber wiring"),
    )
}

/// What puts the server lemonfiber runs back where it could not be at once.
pub(crate) fn wired_again() -> Remedy {
    Remedy::new("Then wire the stack, which puts the media server lemonfiber runs back")
        .with_detail("lemonfiber seed")
}

/// The refusal while the server lemonfiber runs, called `name`, does not answer in the place of
/// the one that was left.
pub(crate) fn not_back(name: &str) -> Problem {
    Problem::new(
        connect::OURS_NOT_BACK,
        format!("your own server is left, and {name}, which lemonfiber runs, does not answer yet"),
        "Nothing that belongs to it was handed on yet. What is left to do is done the next time \
         the stack is wired.",
        Remedy::new("Wait for it to finish starting, then finish leaving your own")
            .with_detail("lemonfiber media-server disconnect"),
    )
}

/// The refusal where the request service, called `name`, could not start over for `why`.
pub(crate) fn not_started_over(name: &str, why: &str) -> Problem {
    Problem::new(
        connect::NOT_STARTED_OVER,
        format!("{name} could not start over: {}", cut(why, LONGEST_SAID)),
        "It keeps what it holds, and a backup that was made of it stays.",
        Remedy::new("Put right what it names, and do this again"),
    )
}

/// The refusal where what the request service, called `name`, held could not be put back for
/// `why`, which names where it is.
pub(crate) fn not_put_back(name: &str, why: &str) -> Problem {
    Problem::new(
        connect::NOT_STARTED_OVER,
        format!("{name} is stopped: {}", cut(why, LONGEST_SAID)),
        "Nothing it held is lost, and a backup that was made of it stays.",
        Remedy::new("Put right what it names, and do this again"),
    )
}

/// The refusal where the request service, called `name`, holds nothing any more and does not run
/// yet for `why`, `kept` being the backup of what it held.
pub(crate) fn emptied_not_set_up(name: &str, why: &str, kept: Option<&str>) -> Problem {
    let backup = kept.map_or_else(
        || "in the backup made just before".to_owned(),
        |at| format!("in the backup {at}"),
    );
    Problem::new(
        connect::NOT_STARTED_OVER,
        format!(
            "{name} is emptied, and stopped until it can be set up: {}",
            cut(why, LONGEST_SAID)
        ),
        format!("Everything it held until then is {backup}."),
        Remedy::new("Put right what it names, then wire the stack").with_detail("lemonfiber seed"),
    )
}

/// The refusal to end the connection to the server called `name`, which answers, while `left` is
/// there still.
pub(crate) fn there_still(name: &str, left: &[ConnectionLeft]) -> Problem {
    let left: Vec<String> = left
        .iter()
        .map(|one| format!("{} ({})", one.what, cut(&one.why, LONGEST_SAID)))
        .collect();
    Problem::new(
        connect::THERE_STILL,
        format!("{name} answers, and not everything lemonfiber made there is out of it"),
        format!(
            "These are there still, with what stands in the way: {}. Nothing else in the stack is \
             wired until they are out or you end the connection without that.",
            left.join("; ")
        ),
        Remedy::new("Put right what stands in the way, and wire the stack, which tries again")
            .with_detail("lemonfiber seed"),
    )
    .or_try(
        Remedy::new(
            "Or end the connection and leave those there. Then take them out yourself, signed in \
             to that server as its administrator: each key among its API keys, each account among \
             its users",
        )
        .with_detail("lemonfiber media-server disconnect --forget"),
    )
}

/// The refusal where, once it stands in its place, another server answers than the one the
/// operator connected at `address`.
pub(crate) fn another_behind(address: &str) -> Problem {
    Problem::new(
        connect::NOT_ONE_SERVER,
        format!("another server answers now than the one you connected at {address}"),
        "It says another id than the one you agreed to. Nothing was made at either.",
        Remedy::new("Give an address that opens the same server on every device at home"),
    )
}

/// The refusal to connect a server while `handed`, services beside the media server, hold its
/// credential for as long as they run.
pub(crate) fn credential_beside(handed: &str) -> Problem {
    Problem::new(
        connect::CREDENTIAL_BESIDE,
        format!("these hold the credential of the media server lemonfiber runs: {handed}"),
        format!("They would send it to yours once it stands in that place. {UNCHANGED}"),
        Remedy::new(
            "Take that grant back, or remove them, and connect again; see what each holds first",
        )
        .with_detail("lemonfiber plugin list"),
    )
}

/// The refusal to connect a server while the decline service, which the plugin `plugin` brings,
/// cannot be told whose locks it may take over there.
pub(crate) fn whose_untold(plugin: &str) -> Problem {
    Problem::new(
        connect::DECLINE_TOO_OLD,
        format!("{plugin} is too old to be used beside a media server of your own"),
        format!(
            "It can't be told which accounts there are lemonfiber's, so it would open accounts your \
             server locked for wrong passwords. {UNCHANGED}"
        ),
        Remedy::new("Update it, and connect again")
            .with_detail(format!("lemonfiber plugin update {plugin}")),
    )
}

/// The refusal while the service that holds the key filed as `app` could not be told to let go of
/// it for `why`.
pub(crate) fn not_let_go(app: &str, why: &str) -> Problem {
    Problem::new(
        connect::CREDENTIAL_BESIDE,
        format!(
            "the service that holds the key {app} could not be told to let go of it: {}",
            cut(why, LONGEST_SAID)
        ),
        "It would send that key to the other media server, so that one does not take the place \
         yet.",
        Remedy::new("Start the stack, then do this again").with_detail("lemonfiber up"),
    )
}
