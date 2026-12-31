//! What is said where a reset was not made.

use crate::app::remove::becomes;
use crate::commands::{reissue, remove};
use crate::error::{codes, Problem, Remedy};
use crate::instant::Instant;
use crate::ports::service::{Member, TakenOut};

/// Said where the media server will not say who holds an account.
pub(super) fn unreadable() -> Problem {
    Problem::new(
        codes::reissue::UNREADABLE,
        "the media server would not say who holds an account, so nothing was reset",
        "A reset starts by finding the account, and that read did not answer",
        Remedy::new("Check the media server is running, then run this again"),
    )
}

/// Said where nobody by that name is in the household.
pub(super) fn nobody_here(name: &str) -> Problem {
    Problem::new(
        codes::reissue::NOBODY_HERE,
        format!("nobody called {name} is in this household"),
        "Nothing was reset. The name has to match an account the media server holds, though not \
         its capitalisation",
        Remedy::new("Run lemonfiber household to see who is here"),
    )
}

/// Said where the account named is the one lemonfiber signs in as.
pub(super) fn itself(name: &str) -> Problem {
    Problem::new(
        codes::reissue::RUNS_THE_SERVER,
        format!("{name} is the account lemonfiber signs in to the media server as"),
        "Nothing was reset. A password lemonfiber does not hold would leave it nothing to sign \
         in with",
        Remedy::new("See which credential is its password, and replace it with --rotate")
            .with_detail("lemonfiber credentials"),
    )
}

/// Said where another administrator's reset was asked for anywhere but at the command line.
pub(super) fn at_the_terminal(name: &str) -> Problem {
    Problem::new(
        codes::reissue::AT_THE_TERMINAL,
        format!("{name} administers the media server, so they get no link"),
        "Nothing was reset. Whoever held the link would become an administrator. A new password \
         is shown once on the command line instead, where nothing keeps it",
        Remedy::new("Run this on the machine lemonfiber runs on").with_detail(reissue(name)),
    )
}

/// Said where `name`'s account is switched off and administers the media server still.
pub(super) fn still_administers(name: &str) -> Problem {
    Problem::new(
        codes::reissue::STILL_ADMINISTERS,
        format!("{name} is switched off and still administers the media server"),
        "Nothing was reset. A new way in would let them administer it again, and lemonfiber cannot \
         tell whether they are meant to",
        Remedy::new(format!(
            "If {name} is not to administer it any more, switch the account on and take that right \
             away on the media server's own page, in one save where that page allows it: the \
             server may refuse to take the right while the account stays off. Then run this again straight away: until that is done, \
             the password they had opens the account"
        ))
        .with_detail(reissue(name)),
    )
    .or_try(
        Remedy::new(format!(
            "If you switched {name} off yourself and want them back as an administrator, switch \
             the account on there first, then run this again"
        ))
        .with_detail(reissue(name)),
    )
    .or_try(Remedy::new(
        "If wrong passwords made the media server lock the account, switch it on there, which \
         ends that lock",
    ))
}

/// Said where the media server would not finish `name`'s reset.
///
/// How far it came is not known here, so nothing is claimed of the password they had. The offer it
/// began stands, so the account is taken back at `until` like any other.
pub(in crate::app::invite) fn would_not_reissue(name: &str, until: Instant) -> Problem {
    Problem::new(
        codes::reissue::WOULD_NOT_REISSUE,
        format!("the media server did not finish resetting {name}'s password"),
        format!(
            "The password they had may have stopped working, and nobody was told another one. \
             Unless this is finished by {}, lemonfiber takes the account back, and then no \
             password opens it",
            until.said()
        ),
        Remedy::new("Check the media server is running, then run this again, which finishes it")
            .with_detail(reissue(name)),
    )
}

/// Said where the media server would not finish the reset of `name`, another administrator,
/// who is one still where `administers`.
pub(super) fn would_not_reset(name: &str, administers: bool) -> Problem {
    let meaning = if administers {
        "They are still an administrator, and nobody was told a new password"
    } else {
        "They may be no administrator until it is finished, which gives them that right back, \
         and nobody was told a new password"
    };
    Problem::new(
        codes::reissue::WOULD_NOT_RESET,
        format!("the media server did not finish resetting {name}, an administrator of it"),
        meaning,
        Remedy::new("Check the media server is running, then run this again, which finishes it")
            .with_detail(reissue(name)),
    )
}

/// What is said of the keys made for somebody, `revoked` or not.
pub(super) const fn of_keys(revoked: bool) -> &'static str {
    if revoked {
        "Every key made for them is revoked."
    } else {
        "The keys made for them could not be revoked, so a program that holds one still gets in. \
         Do this again."
    }
}

/// Said of the keys where more than one person is on record under the name of a lost device's
/// person.
pub(super) const SEVERAL_KEYS: &str = "No key was revoked, because more than one person is on \
                                       record under that name, so every key made for them still \
                                       works.";

/// Said of the keys where nobody is on record under the name of a lost device's person.
pub(super) const NOBODYS_KEYS: &str = "No key was revoked, because nobody can be found on record \
                                       under that name, so a key made for them still works.";

/// Said where more than one person is on record under the name of a lost device's person.
const SEVERAL: &str = "Lemonfiber's own record holds more than one person under that name, so \
                       nobody was signed out of lemonfiber.";

/// Said where a live stream of a lost device's person is open and the media server is silent.
pub(super) const WATCHING: &str = "Whoever is watching live television with it may go on until \
                                   the media server answers again";

/// What ending what lemonfiber itself holds open for one person came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ended {
    /// Whether every session of theirs was ended.
    pub(super) sessions: bool,
    /// Whether a live stream of theirs was open, which only the media server closes.
    pub(super) watching: bool,
}

/// What became at lemonfiber of what its own record holds under the name of a lost device's
/// person, where the media server did not say who is in the household.
fn by_record(ended: Ended) -> String {
    let said = if ended.sessions {
        "Whoever lemonfiber's own record holds under that name is signed out of lemonfiber. \
         Somebody renamed since may have to sign in again."
    } else {
        "Whoever lemonfiber's own record holds under that name could not be signed out of \
         lemonfiber."
    };
    if ended.watching {
        format!("{said} {WATCHING}.")
    } else {
        said.to_owned()
    }
}

/// What became of the sessions a lost device's person had at lemonfiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Here {
    /// Every one ended.
    Ended,
    /// They could not be ended.
    Open,
    /// Which account is theirs could not be told.
    Untold,
    /// The media server did not say who is in the household: what lemonfiber's own record holds
    /// under their name was ended, or could not be.
    Remembered(Ended),
    /// The media server did not say, and more than one person is on record under their name.
    Several,
}

impl Here {
    /// Whether they were `ended`.
    pub(super) const fn of(ended: bool) -> Self {
        if ended {
            Self::Ended
        } else {
            Self::Open
        }
    }

    /// What the operator is told of `name`'s.
    fn said(self, name: &str) -> String {
        match self {
            Self::Ended => format!("{name} is signed out of lemonfiber."),
            Self::Open => {
                format!("{name} could not be signed out of lemonfiber. Do this again.")
            }
            Self::Untold => format!(
                "Which account is {name}'s could not be told, so {name} is not signed out of \
                 lemonfiber. Do this again once the media server answers."
            ),
            Self::Remembered(ended) => format!(
                "The media server did not say who is in the household. {} Do this again once it \
                 answers.",
                by_record(ended)
            ),
            Self::Several => format!(
                "The media server did not say who is in the household. {SEVERAL} Do this again \
                 once it answers."
            ),
        }
    }
}

/// The way on that takes `name` out of the household, with what that does to their account at
/// `host`.
fn taking_out(name: &str, host: &str, taken_out: TakenOut) -> Remedy {
    let does = becomes(host, taken_out);
    Remedy::new(format!("Or take {name} out of the household, which {does}"))
        .with_detail(remove(name))
}

/// Said where the account of `member` and its password are held at `host`.
pub(super) fn held_outside(member: &Member, host: &str) -> Problem {
    let name = &member.name;
    Problem::new(
        codes::reissue::HELD_OUTSIDE,
        format!("{name}'s password is at {host}, so it cannot be reset here"),
        "Nothing was reset. The account and its password are held there, so that is where they \
         are changed",
        Remedy::new(format!(
            "Have it changed at {host}, by {name} or by whoever manages that account there"
        )),
    )
    .or_try(taking_out(name, host, member.taken_out))
}

/// Said where a device of `name`'s is lost and their account is held at `host`, with what became
/// of their sessions here and of the request service where there is one.
pub(super) fn share_stays(
    name: &str,
    (host, taken_out): (&str, TakenOut),
    (here, requests): (Here, String),
) -> Problem {
    let meaning = [
        Some(format!(
            "{name}'s account is held at {host}, and nothing here signs the device out of it. \
             While the media server is shared with that account, whoever has the device can go \
             on watching, and may be able to sign in to lemonfiber again."
        )),
        Some(here.said(name)),
        Some(requests),
    ];
    Problem::new(
        codes::reissue::SHARE_STAYS,
        format!("a lost device of {name}'s may still be watched on"),
        spoken(meaning),
        Remedy::new(format!(
            "Have the device signed out at {host}, by {name} or by whoever manages that account \
             there"
        )),
    )
    .or_try(taking_out(name, host, taken_out))
}

/// The command that finishes a reset of `name` for a lost device.
pub(super) fn again(name: &str) -> String {
    crate::commands::reissue_lost(name, true)
}

/// Why an account was not switched off, and whether every device the media server names for it
/// was signed out instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unswitched {
    /// It administers the media server, which switching it off would end.
    RunsIt {
        /// Whether its devices were signed out.
        devices: bool,
    },
    /// The media server did not say that it did.
    Tried {
        /// Whether its devices were signed out.
        devices: bool,
    },
    /// Which account it is could not be told, so nothing was asked about it.
    Untold,
    /// The media server did not say who is in the household, so it was asked nothing: what
    /// lemonfiber's own record holds under that name was ended, or could not be.
    Remembered(Ended),
    /// The media server did not say, and more than one person is on record under that name.
    Several,
}

/// Said where `name`'s account was switched off because `why` kept a new way in from being
/// made, with what became of the keys and of the request service where there is one.
pub(super) fn switched_off(name: &str, why: Problem, requests: String) -> Problem {
    let meaning = [
        Some(
            "Nobody gets in with it, the lost device included, and every device of theirs is \
             signed out of the media server and of lemonfiber."
                .to_owned(),
        ),
        Some(requests),
        Some(format!(
            "They have no new way in yet, because {}",
            why.summary
        )),
    ];
    finishing(
        why,
        Problem::new(
            codes::reissue::SWITCHED_OFF,
            format!("{name}'s account is switched off"),
            spoken(meaning),
            Remedy::new("Then run this again, which switches the account on with a new way in")
                .with_detail(again(name)),
        ),
    )
}

/// Said where `why` kept a new way in for `name` from being made and their account is on
/// still, `how` that came and what became of the request service where there is one.
pub(super) fn still_on(name: &str, why: Problem, (how, requests): (Unswitched, String)) -> Problem {
    let because = match how {
        Unswitched::RunsIt { .. } => {
            "It administers the media server, and switching it off would take that right away."
        }
        Unswitched::Tried { .. } => "The media server did not say that it switched it off.",
        Unswitched::Untold | Unswitched::Remembered(_) | Unswitched::Several => {
            "The media server did not say who is in the household, so which account is theirs \
             could not be told, and none was switched off."
        }
    };
    let devices = match how {
        Unswitched::RunsIt { devices: true } | Unswitched::Tried { devices: true } => {
            "Every device it named for them is signed out of it and of lemonfiber. One that was \
             not used lately may not be among them, and whoever knows the password can sign in \
             again."
        }
        Unswitched::Remembered(_) | Unswitched::Several => {
            "Nothing was done at the media server, so the lost device may still be signed in there."
        }
        _ => {
            "The lost device could not be signed out of it or of lemonfiber, and may still be \
             signed in there."
        }
    };
    let (here, summary) = match how {
        Unswitched::RunsIt { .. } | Unswitched::Tried { .. } => {
            (None, format!("{name}'s account is still switched on"))
        }
        Unswitched::Remembered(ended) => (Some(by_record(ended)), not_shut_out(name)),
        Unswitched::Several => (Some(SEVERAL.to_owned()), not_shut_out(name)),
        Unswitched::Untold => (None, not_shut_out(name)),
    };
    let meaning = [
        Some(because.to_owned()),
        here,
        Some(devices.to_owned()),
        Some(requests),
        Some(format!(
            "They have no new way in yet, because {}",
            why.summary
        )),
    ];
    finishing(
        why,
        Problem::new(
            codes::reissue::STILL_ON,
            summary,
            spoken(meaning),
            Remedy::new(
                "Once the media server answers, run this again on the machine lemonfiber runs \
                 on, which does what is left",
            )
            .with_detail(again(name)),
        ),
    )
}

/// Said first where nothing was done at the media server for a lost device of `name`'s.
fn not_shut_out(name: &str) -> String {
    format!("a lost device of {name}'s is not shut out of the media server")
}

/// `sentences` as one text, those there are.
fn spoken<const MOST: usize>(sentences: [Option<String>; MOST]) -> String {
    let said: Vec<String> = sentences.into_iter().flatten().collect();
    said.join(" ")
}

/// `said`, with what puts `why` right before its own remedy.
fn finishing(why: Problem, mut said: Problem) -> Problem {
    let own = std::mem::replace(&mut said.remedies, why.remedies);
    said.remedies.extend(own);
    said.detail = why.detail;
    said
}

#[cfg(test)]
mod tests;
