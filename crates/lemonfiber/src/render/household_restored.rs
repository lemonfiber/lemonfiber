//! What a restore of the household's accounts will do and did for the people in them: whom it
//! keeps out, who has to be invited again, and what could not be told.

use lemonfiber_core::model::{
    Choice, ComesBack, HouseholdAfterRestore, HouseholdChoice, HouseholdForetold,
    HouseholdRestored, HouseholdToldBy, KeptOut, KeptOutHow, RoleEnded, StuckIn,
};
use lemonfiber_words::text::plain;

use super::Lines;

/// Said before and after: a backup holds the passwords of its day.
const PASSWORDS: &str = "Everybody signs in with the password they had when the backup was made.";

/// What a restore will do for the people in the household, said before it begins.
pub(super) fn foretold(household: Option<&HouseholdForetold>) -> Lines {
    let mut lines = Lines::default();
    let Some(household) = household else {
        return lines;
    };
    lines.spaced(match household.kept_out {
        HouseholdToldBy::Asked => {
            "It brings the household's accounts back. The media server is first asked who is in \
             the household now, where only this machine reaches it, and whoever is not stays out. \
             Which accounts open without a password is told only then. Where it cannot say, it \
             stays stopped until you have said yes to everybody who comes back."
        }
        HouseholdToldBy::Noted | HouseholdToldBy::Untold => {
            "It brings the household's accounts back, and only whom lemonfiber removed itself \
             stays out. The media server stays stopped until you have said yes to everybody else \
             who comes back, by name."
        }
    });
    if let Some(why) = &household.why {
        lines.put(format!("That is because {}.", plain(why)));
    }
    let warned = [&household.administrator, &household.untried];
    for said in warned.into_iter().flatten() {
        lines.put(format!("{}.", plain(said)));
    }
    if !household.noted.is_empty() {
        lines.put(format!(
            "Removed since the backup, and removed again: {}.",
            plain(&household.noted.join(", "))
        ));
    }
    lines.put(format!(
        "{PASSWORDS} Whoever joined since has to be invited again."
    ));
    lines
}

/// What a restore, or the first start after it, did for the people in the household; nothing
/// where it brought no accounts back.
pub(super) fn restored(household: &HouseholdRestored) -> Lines {
    let mut lines = Lines::default();
    if *household == HouseholdRestored::default() {
        return lines;
    }
    if let Some(shut) = &household.household_shut {
        lines.spaced(format!("{}.", plain(&shut.why)));
        lines.extend(stuck(&shut.stuck));
        lines.put(format!("{}.", plain(&shut.remedy)));
    }
    lines.extend(coming(&household.household_back));
    lines.extend(kept_out(&household.kept_out, &household.invite_again));
    lines.extend(role_ended(&household.role_ended));
    if let Some(why) = &household.household_untold {
        lines.put(plain(why));
    }
    for one in &household.household_noted {
        lines.put(format!(
            "  {}: {}",
            plain(&one.target),
            plain(&one.because.to_the_operator())
        ));
    }
    if household.household_shut.is_none() {
        lines.put(format!(
            "{PASSWORDS} One changed since does not work any more. The media server may not \
             remember every change."
        ));
    }
    lines
}

/// What the last restore did for the household that still stands.
pub(super) fn standing(household: Option<&HouseholdAfterRestore>) -> Lines {
    let mut lines = Lines::default();
    let Some(household) = household else {
        return lines;
    };
    lines.spaced(format!("Since the restore of {}:", household.at.said()));
    lines.extend(kept_out(&household.kept_out, &household.invite_again));
    lines.extend(role_ended(&household.role_ended));
    if let Some(why) = &household.untold {
        lines.put(plain(why));
    }
    if !household.older_password.is_empty() {
        lines.put(format!(
            "The password of before the restore does not work any more, and the one of the backup \
             does, for: {}. For a new one: lemonfiber reissue <name>.",
            plain(&household.older_password.join(", "))
        ));
    }
    if let Some(why) = &household.older_password_untold {
        lines.put(format!("{}.", plain(why)));
    }
    if !household.stuck.is_empty() {
        lines.put("The media server stays stopped, because these could not be kept out:");
        lines.extend(stuck(&household.stuck));
    }
    lines.extend(coming(&household.back));
    lines
}

/// What a choice for whom a restore brought back follows with, or that it is made.
pub(super) fn chosen(report: &HouseholdChoice) -> Lines {
    let mut lines = named(&report.names);
    if !report.kept_out.is_empty() {
        lines.spaced("These do not come back:");
        lines.extend(kept_out(&report.kept_out, &[]));
    }
    lines.extend(role_ended(&report.role_ended));
    let name = report.name.as_deref().map(plain).unwrap_or_default();
    let command = report.choice.command();
    let (done, about) = match report.choice {
        Choice::KeepOut => (format!("{name} is kept out"), format!(" {name}")),
        Choice::Agree => ("They come back".to_owned(), String::new()),
    };
    lines.put(format!("{}.", plain(&report.said)));
    lines.spaced(if report.done {
        format!("{done}. Run {} to go on.", report.next)
    } else {
        format!(
            "Nothing has been changed. Run `lemonfiber {command}{about} --offer {}` to go ahead.",
            report.offer
        )
    });
    lines
}

/// Everybody who comes back switched on, and what the media server waits for.
fn coming(back: &[ComesBack]) -> Lines {
    let mut lines = named(back);
    if !back.is_empty() {
        lines.put(format!(
            "Nobody can sign in before you say yes to them with lemonfiber {}. Keep somebody out \
             first with lemonfiber {} <name>.",
            Choice::Agree.command(),
            Choice::KeepOut.command()
        ));
    }
    lines
}

/// Everybody who comes back switched on, by name.
fn named(back: &[ComesBack]) -> Lines {
    let mut lines = Lines::default();
    if back.is_empty() {
        return lines;
    }
    lines.spaced("These accounts come back:");
    for one in back {
        let administers = if one.administers {
            " administers the media server"
        } else {
            ""
        };
        lines.put(format!("  {}{administers}", plain(&one.name)));
    }
    lines
}

/// Each account that could not be kept out, with why.
fn stuck(stuck: &[StuckIn]) -> Lines {
    let mut lines = Lines::default();
    for one in stuck {
        lines.put(format!("  {}: {}", plain(&one.name), plain(&one.why)));
    }
    lines
}

/// Each account that comes back without the role of administrator it had, by name.
fn role_ended(ended: &[RoleEnded]) -> Lines {
    let mut lines = Lines::default();
    if !ended.is_empty() {
        let names: Vec<&str> = ended.iter().map(|one| one.name.as_str()).collect();
        lines.put(format!(
            "They administered the media server in the backup and have stopped since, so they do \
             not come back as administrators: {}.",
            plain(&names.join(", "))
        ));
    }
    lines
}

/// Each account kept out with what gives a new way in, and each who is to be invited again.
fn kept_out(kept_out: &[KeptOut], invite_again: &[String]) -> Lines {
    let mut lines = Lines::default();
    for one in kept_out {
        let how = match one.how {
            KeptOutHow::Removed => "was removed again",
            KeptOutHow::SwitchedOff => "is switched off",
        };
        let again = one.again.as_ref().map_or_else(String::new, |again| {
            format!(". For a new way in: {}", plain(again))
        });
        let why = one.why.as_ref();
        let why = why.map_or_else(String::new, |why| format!(", because {}", plain(why)));
        lines.put(format!("  {} {how}{why}{again}", plain(&one.name)));
    }
    if !invite_again.is_empty() {
        lines.put(format!(
            "Joined after the backup was made, so invite them again: {}.",
            plain(&invite_again.join(", "))
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
