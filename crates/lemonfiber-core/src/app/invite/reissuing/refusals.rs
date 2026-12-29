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
