//! Why the operator's own server is not connected, in words that say what to do next.

use lemonfiber_manifest::container::Own;

use super::address::Unusable;
use super::proving::{Given, Place, MOST};
use super::stating::{cut, Stated, Unstated};
use crate::error::codes::connect;
use crate::error::{Problem, Remedy};

mod returning;

pub(crate) use returning::{not_answering_to_leave, not_back, requests_would_stay, wired_again};

/// The most characters shown of what a server or a transport said for itself.
const LONGEST_SAID: usize = 200;

/// Said wherever a proof fails.
const UNCHANGED: &str = "Nothing was changed, here or at your server.";

/// Why a server is not proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unproven {
    /// It could not be read from one of the three places.
    Unread(Place, Untold),
    /// It presents a certificate no public authority vouches for and nobody agreed to,
    /// whose SHA-256 this is.
    Certificate(String),
    /// The engine will not set this for the program that would carry to it.
    Unset(String),
    /// Another server answers in one of the three places.
    Another(Place),
    /// Its release is older than the oldest it is connected at.
    Older(Stated),
    /// Its release is of a major it is not connected at.
    OfNoMajor(Stated),
    /// It is on another machine and nothing that crosses to it would be encrypted.
    Unencrypted(Stated),
}

/// Why what a server says of itself was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Untold {
    /// Nothing answered, and why.
    Unreached(String),
    /// It pointed somewhere else, and where, where it said.
    Redirected(Option<String>),
    /// It answered with this status.
    Status(u16),
    /// It answered more than is read.
    TooLarge,
    /// Its answer did not hold what it is told by.
    Without(Unstated),
}

/// The refusal of an address that is none, `given` as the operator wrote it.
pub(crate) fn unusable(why: Unusable, given: &str) -> Problem {
    let given = cut(given, LONGEST_SAID);
    match why {
        Unusable::NotOne => Problem::new(
            connect::NOT_AN_ADDRESS,
            format!("{given:?} is not the address of a server"),
            format!(
                "An address starts with http:// or https:// and holds no name, password, \
                 question mark or # . {UNCHANGED}"
            ),
            Remedy::new("Give the address you open your server at in a browser")
                .with_detail(super::EXAMPLE_ADDRESS),
        ),
        Unusable::ItselfAlone => Problem::new(
            connect::THIS_COMPUTER_ALONE,
            format!("{given} means a computer only to that computer itself"),
            format!(
                "The stack runs in containers and your household opens it on other devices, and \
                 to each of those that address means the device it is on. {UNCHANGED}"
            ),
            Remedy::new("Give the address other devices at home open your server at")
                .with_detail(super::EXAMPLE_ADDRESS),
        ),
    }
}

/// The refusal of a certificate digest that is none.
pub(crate) fn not_a_digest(given: &str) -> Problem {
    Problem::new(
        connect::NOT_A_DIGEST,
        format!(
            "{:?} is not the SHA-256 of a certificate",
            cut(given, LONGEST_SAID)
        ),
        format!("One is 64 characters, each a digit or a letter from a to f. {UNCHANGED}"),
        Remedy::new("Copy it whole from the message that asked you to compare it"),
    )
}

/// The refusal of a path that is no whole one.
pub(crate) fn not_a_folder(given: &str) -> Problem {
    Problem::new(
        connect::NOT_A_FOLDER,
        format!(
            "{:?} is not a whole path your server could know a folder under",
            cut(given, LONGEST_SAID)
        ),
        format!(
            "One starts at the top, holds no step back and nothing that is not seen, and is at \
             most 1024 characters. {UNCHANGED}"
        ),
        Remedy::new("Give the path your server itself shows for lemonfiber's media folder")
            .with_detail("such as /media or D:\\Media"),
    )
}

/// The refusal of an answer to another offer than `standing`, the one that stands now.
pub(crate) fn offer_moved(standing: &str) -> Problem {
    Problem::new(
        connect::CONNECTION_OFFER_MOVED,
        "that answers another offer than the one that stands now",
        format!("What the server says of itself, or what was given, differs since. {UNCHANGED}"),
        Remedy::new("Read the offer again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {standing}")),
    )
    .in_state(crate::error::State::Guided)
}

/// The refusal where nothing here can be the operator's own server.
pub(crate) fn not_offered() -> Problem {
    Problem::new(
        connect::OWN_SERVER_NOT_OFFERED,
        "the media server here cannot be one you run yourself",
        format!(
            "There is no media server in this stack, or the plugin that brings it does not say \
             how one of your own is connected. {UNCHANGED}"
        ),
        Remedy::new("See which media server the stack uses").with_detail("lemonfiber wiring"),
    )
}

/// The refusal where the server's filler, called `name`, could not be asked, and `why` where
/// it said.
pub(crate) fn filler_silent(name: &str, why: Option<&str>) -> Problem {
    let refused = Problem::new(
        connect::FILLER_SILENT,
        format!("the part of the stack that talks to {name} did not do what it was asked"),
        "A server of your own is connected through that part, so nothing further was done",
        Remedy::new("Start the stack, then do this again").with_detail("lemonfiber up"),
    );
    match why {
        Some(why) => refused.with_detail(cut(why, LONGEST_SAID)),
        None => refused,
    }
}

/// The refusal where one is connected already, called `name`.
pub(crate) fn already(name: &str) -> Problem {
    Problem::new(
        connect::ALREADY_CONNECTED,
        format!("{name} is connected already"),
        "One media server stands in the stack at a time. Nothing was changed.",
        Remedy::new("See how it stands").with_detail("lemonfiber media-server"),
    )
}

/// The refusal to take the media server's place from the one connected, called `name`.
pub(crate) fn still_connected(name: &str) -> Problem {
    Problem::new(
        connect::ALREADY_CONNECTED,
        format!("{name}, your own media server, is connected in that place"),
        "What lemonfiber made there can only be taken out while it is connected. Nothing was \
         changed.",
        Remedy::new("Disconnect it first, then do this again")
            .with_detail("lemonfiber media-server disconnect"),
    )
}

/// The refusal to stop or take over what else runs on this machine, where the one connected,
/// called `name`, runs.
pub(crate) fn runs_here(name: &str) -> Problem {
    Problem::new(
        connect::ALREADY_CONNECTED,
        format!("{name}, your own media server, runs on this machine and is connected"),
        "This could stop it or start another in its place, and lemonfiber does neither to a \
         server of yours. Nothing was changed.",
        Remedy::new("Disconnect it first, then do this again")
            .with_detail("lemonfiber media-server disconnect"),
    )
}

/// The refusal of the server at `address`, which is the one lemonfiber runs.
pub(crate) fn our_own(address: &str) -> Problem {
    Problem::new(
        connect::OUR_OWN,
        format!("{address} opens the media server lemonfiber already runs"),
        format!(
            "It answers with that server's id, so it would be connected to itself. {UNCHANGED}"
        ),
        Remedy::new("Give the address of your own media server"),
    )
}

/// The refusal of `address` where lemonfiber itself is what answers there, in front of the
/// server that is connected.
pub(crate) fn through_here(address: &str) -> Problem {
    Problem::new(
        connect::OUR_OWN,
        format!("{address} opens your server through lemonfiber itself"),
        format!("The way to your server would lead back to where it starts. {UNCHANGED}"),
        Remedy::new("Give the address your own media server itself answers at"),
    )
}

/// The refusal while the request service, called `name`, is set up with another media server.
pub(crate) fn requests_in_use(name: &str) -> Problem {
    Problem::new(
        connect::REQUESTS_IN_USE,
        format!("{name} is already set up with another media server, and cannot start over"),
        format!("It knows the people of that server, and none of yours. {UNCHANGED}"),
        Remedy::new("Keep using the media server lemonfiber runs"),
    )
}

/// The refusal where the request service, called `name`, would start over and the operator did
/// not agree to that.
pub(crate) fn start_over_unagreed(name: &str) -> Problem {
    Problem::new(
        connect::START_OVER_UNAGREED,
        format!("{name} starts over, and you did not agree to that yet"),
        format!(
            "Every request, everybody it knows and the settings you made in it are forgotten, and \
             everybody is invited again. {UNCHANGED}"
        ),
        Remedy::new("Agree to it beside the offer").with_detail("--agree-start-over"),
    )
    .in_state(crate::error::State::Guided)
}

/// The refusal where the operator agreed to a start over and nothing starts over.
pub(crate) fn nothing_starts_over() -> Problem {
    Problem::new(
        connect::NOTHING_STARTS_OVER,
        "nothing starts over, and you agreed to it",
        format!("No request service here knows the people of another media server. {UNCHANGED}"),
        Remedy::new("Read the offer again, and answer it as it stands"),
    )
    .in_state(crate::error::State::Guided)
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

/// The refusal while the request service, called `name`, does not say whether it is set up.
pub(crate) fn requests_unread(name: &str) -> Problem {
    Problem::new(
        connect::REQUESTS_IN_USE,
        format!("{name} did not say whether it is already set up"),
        format!("Set up, it would know the people of another media server. {UNCHANGED}"),
        Remedy::new("Start it, and do this again").with_detail("lemonfiber up"),
    )
}

/// The refusal where none is connected.
pub(crate) fn none_connected() -> Problem {
    Problem::new(
        connect::NOT_CONNECTED,
        "no media server of your own is connected",
        "The stack uses the media server lemonfiber runs. Nothing was changed.",
        Remedy::new("Connect yours at the address you open it at")
            .with_detail("lemonfiber media-server connect http://192.168.1.20:8096"),
    )
}

/// The refusal where the program that stands in the server's place, called `name`, did not
/// start.
pub(crate) fn not_standing(name: &str) -> Problem {
    Problem::new(
        connect::NOT_STANDING,
        format!("the stack could not be started again with your own server in the place of {name}"),
        "Nothing was made at your server.",
        Remedy::new("See what the stack says is wrong").with_detail("lemonfiber doctor"),
    )
}

/// The refusal where every name lemonfiber's account could have in the stack of `mark` is
/// taken.
pub(crate) fn names_taken(mark: &str) -> Problem {
    Problem::new(
        connect::NAMES_TAKEN,
        format!("every name lemonfiber would give its account there is taken, ending in {mark}"),
        "The accounts that have them were left as they are, and none was made.",
        Remedy::new("Remove the ones a connection you ended left behind, then do this again"),
    )
}

/// The refusal where this machine gives no randomness to make a password from.
pub(crate) fn no_randomness() -> Problem {
    Problem::new(
        connect::NO_RANDOMNESS,
        "the computer lemonfiber runs on gave nothing random to make a password from",
        format!("A password that could be guessed would open your server. {UNCHANGED}"),
        Remedy::new("Do this again; if it keeps failing, restart the computer lemonfiber runs on"),
    )
}

/// The refusal of another server than the connected one, called `name`, at `address`.
pub(crate) fn not_the_connected(name: &str, address: &str) -> Problem {
    Problem::new(
        connect::NOT_ONE_SERVER,
        format!("the server at {address} is another one than {name}"),
        format!("Only the server that is connected can be given another address. {UNCHANGED}"),
        Remedy::new("Give an address that opens the connected server, or disconnect it first")
            .with_detail("lemonfiber media-server disconnect"),
    )
}

/// The refusal to remove `name`, for whom lemonfiber made no account there.
pub(crate) fn not_made_for(name: &str) -> Problem {
    Problem::new(
        connect::NOT_MADE_FOR,
        format!(
            "lemonfiber made no account for {:?} there",
            cut(name, LONGEST_SAID)
        ),
        format!("Only accounts lemonfiber made can go with the connection. {UNCHANGED}"),
        Remedy::new("See whose accounts can go").with_detail("lemonfiber media-server disconnect"),
    )
}

/// The refusal of the server at `address`, whose own first setup was never done.
pub(crate) fn not_set_up(address: &str) -> Problem {
    Problem::new(
        connect::OWN_SERVER_NOT_SET_UP,
        "that server has not been set up yet",
        "Nobody owns it, so nobody can let lemonfiber in. Nothing was made there.",
        Remedy::new("Open it and finish its own setup, then do this again").with_detail(address),
    )
}

/// The refusal where another server answers `from` a place than at `address`.
pub(crate) fn another(from: Place, address: &str) -> Problem {
    Problem::new(
        connect::NOT_ONE_SERVER,
        format!(
            "another server answers {} than the one you connected at {address}",
            place(from)
        ),
        format!("Both were asked who they are, and their ids differ. {UNCHANGED}"),
        Remedy::new("Give an address that opens the same server on every device at home"),
    )
}

/// The refusal of the server at `given`, which is not proved for `why` as `own` says which
/// releases it is connected at.
pub(crate) fn refused(why: &Unproven, given: &Given, own: &Own) -> Problem {
    match why {
        Unproven::Unread(from, untold) => unread(*from, untold, given),
        Unproven::Certificate(sha256) => Problem::new(
            connect::CERTIFICATE_UNKNOWN,
            format!(
                "no public authority vouches for the certificate {} presents",
                at(Place::Inside, given)
            ),
            format!(
                "Its SHA-256 is {sha256}. A server with a certificate of its own presents one \
                 like that, and so does somebody pretending to be it. {UNCHANGED}"
            ),
            Remedy::new(
                "Compare it with the SHA-256 of the certificate on your server, and connect again \
                 naming it only if they are the same",
            )
            .with_detail(format!("--certificate {sha256}")),
        )
        .with_detail(sha256.clone()),
        Unproven::Unset(setting) => Problem::new(
            connect::ENGINE_REFUSES,
            "Docker here will not start what lemonfiber puts in front of your own server",
            format!(
                "That program needs {setting} set in its own network, or a film would stutter, \
                 and Docker refuses to set it. {UNCHANGED}"
            ),
            Remedy::new(
                "Update Docker and the computer lemonfiber runs on, and connect again; until \
                 then keep using the media server lemonfiber runs",
            ),
        )
        .with_detail(setting.clone()),
        Unproven::Another(from) => Problem::new(
            connect::NOT_ONE_SERVER,
            format!(
                "another server answers {} than from inside the stack",
                place(*from)
            ),
            format!("Both were asked who they are, and their ids differ. {UNCHANGED}"),
            Remedy::new("Give an address that opens the same server on every device at home"),
        ),
        Unproven::Older(stated) => Problem::new(
            connect::RELEASE_TOO_OLD,
            format!(
                "{} runs {}, and the oldest version that can be connected is {}",
                stated.name, stated.version, own.from
            ),
            UNCHANGED,
            Remedy::new(format!(
                "Update it to {} or newer, then connect again",
                own.from
            )),
        ),
        Unproven::OfNoMajor(stated) => Problem::new(
            connect::RELEASE_UNPROVEN,
            format!(
                "{} runs {}, which this version of lemonfiber was not tried with",
                stated.name, stated.version
            ),
            format!(
                "The oldest version that can be connected is {}, and of the ones after it those \
                 starting with {}. {UNCHANGED}",
                own.from,
                majors(&own.majors)
            ),
            Remedy::new("Update lemonfiber, then connect again"),
        ),
        Unproven::Unencrypted(stated) => Problem::new(
            connect::UNENCRYPTED,
            format!(
                "{} is on another computer, and {} is not encrypted",
                stated.name,
                given.address.as_str()
            ),
            format!(
                "lemonfiber signs in there as an administrator, and anybody on the network \
                 between could read that. {UNCHANGED}"
            ),
            Remedy::new("Give your server a certificate and connect it at its https address"),
        ),
    }
}

/// The refusal of a server that could not be read `from` one of the three places.
fn unread(from: Place, untold: &Untold, given: &Given) -> Problem {
    let at = at(from, given);
    let place = place(from);
    match untold {
        Untold::Unreached(why) => Problem::new(
            connect::UNREACHED,
            format!("{at} did not answer {place}"),
            format!(
                "{}. {UNCHANGED}",
                cut(why, LONGEST_SAID).trim_end_matches('.')
            ),
            Remedy::new(match from {
                Place::Inside => {
                    "Check that it answers other devices and not only its own computer, and give \
                     its number instead of a name if a name was used"
                }
                Place::Here | Place::Household => {
                    "Check that your server is on, and that this address opens it in a browser on \
                     the computer lemonfiber runs on"
                }
            }),
        ),
        otherwise => Problem::new(
            connect::NOT_SUCH_A_SERVER,
            format!("{at}, read {place}, {}", answered(otherwise)),
            format!("That is not how a server of this kind says who it is. {UNCHANGED}"),
            Remedy::new(
                "Give the address of the server itself, as it opens in a browser, with anything \
                 that belongs after its port",
            ),
        ),
    }
}

/// What a server that answered otherwise than expected did.
fn answered(untold: &Untold) -> String {
    match untold {
        Untold::Unreached(why) => cut(why, LONGEST_SAID),
        Untold::Redirected(None) => "points somewhere else and does not say where".to_owned(),
        Untold::Redirected(Some(to)) => format!("points to {}", cut(to, LONGEST_SAID)),
        Untold::Status(status) => format!("answered {status}"),
        Untold::TooLarge => format!("answered more than the {MOST} bytes that are read"),
        Untold::Without(without) => match without {
            Unstated::NotJson => "answered something that is not JSON",
            Unstated::NoId => "did not say which server it is",
            Unstated::NoRelease => "did not say which version it runs",
            Unstated::NoName => "did not say what it is called",
        }
        .to_owned(),
    }
}

/// The address the server was read at `from` there.
fn at(from: Place, given: &Given) -> &str {
    match (from, &given.household) {
        (Place::Household, Some(household)) => household.as_str(),
        _ => given.address.as_str(),
    }
}

/// Where a read was made from, in words that end a sentence.
const fn place(from: Place) -> &'static str {
    match from {
        Place::Here => "from the computer lemonfiber runs on",
        Place::Inside => "from inside the stack",
        Place::Household => "at the address your household opens",
    }
}

/// `majors` in words.
fn majors(majors: &[u32]) -> String {
    let said: Vec<String> = majors.iter().map(ToString::to_string).collect();
    match said.split_last() {
        Some((last, before)) if !before.is_empty() => format!("{} or {last}", before.join(", ")),
        _ => said.concat(),
    }
}

#[cfg(test)]
mod tests;
