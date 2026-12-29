//! What is said where a reset was not made.

use crate::error::{codes, Problem, Remedy};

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
        Remedy::new("Run this on the machine lemonfiber runs on")
            .with_detail(format!("lemonfiber reissue {name}")),
    )
}

/// Said where the media server would not finish `name`'s reset.
///
/// How far it came is not known here, so nothing is claimed of the password they had.
pub(in crate::app::invite) fn would_not_reissue(name: &str) -> Problem {
    Problem::new(
        codes::reissue::WOULD_NOT_REISSUE,
        format!("the media server did not finish resetting {name}'s password"),
        "The password they had may have stopped working, and nobody was told another one",
        Remedy::new("Check the media server is running, then run this again, which finishes it")
            .with_detail(format!("lemonfiber reissue {name}")),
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
            .with_detail(format!("lemonfiber reissue {name}")),
    )
}

/// The command that finishes a reset of `name` for a lost device.
pub(super) fn again(name: &str) -> String {
    format!("lemonfiber reissue {name} --lost --confirm")
}

/// Said where `name`'s account was switched off because `why` kept a new way in from being
/// made, with what became of the request service where there is one.
pub(super) fn switched_off(name: &str, why: Problem, requests: Option<String>) -> Problem {
    let mut meaning = format!(
        "Nobody gets in with it, the lost device included, and every device of theirs is signed \
         out. They have no new way in yet, because {}",
        why.summary
    );
    if let Some(requests) = requests {
        meaning.push_str(". ");
        meaning.push_str(requests.trim_end_matches('.'));
    }
    finishing(
        why,
        Problem::new(
            codes::reissue::SWITCHED_OFF,
            format!("{name}'s account is switched off"),
            meaning,
            Remedy::new("Then run this again, which switches the account on with a new way in")
                .with_detail(again(name)),
        ),
    )
}

/// Said where `why` kept a new way in for `name` from being made and the media server did not
/// say that it switched the account off.
pub(super) fn still_on(name: &str, why: Problem) -> Problem {
    let meaning = format!(
        "The lost device may still be signed in. They have no new way in either, because {}",
        why.summary
    );
    finishing(
        why,
        Problem::new(
            codes::reissue::STILL_ON,
            format!("{name}'s account could not be switched off"),
            meaning,
            Remedy::new("Check the media server is running too, then run this again")
                .with_detail(again(name)),
        ),
    )
}

/// `said`, with what puts `why` right before its own remedy.
fn finishing(why: Problem, mut said: Problem) -> Problem {
    let own = std::mem::replace(&mut said.remedies, why.remedies);
    said.remedies.extend(own);
    said.detail = why.detail;
    said
}
