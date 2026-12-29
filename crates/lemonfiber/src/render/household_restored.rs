//! What a restore of the household's accounts will do and did for the people in them: whom it
//! keeps out, who has to be invited again, and what could not be told.

use lemonfiber_core::model::{
    Choice, ComesBack, HouseholdAfterRestore, HouseholdChoice, HouseholdForetold,
    HouseholdRestored, HouseholdToldBy, KeptOut, KeptOutHow, StuckIn,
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
             Which accounts open without a password is told only then."
        }
        HouseholdToldBy::Noted | HouseholdToldBy::Untold => {
            "It brings the household's accounts back, and only whom lemonfiber removed itself \
             stays out."
        }
    });
    if let Some(why) = &household.why {
        lines.put(format!("That is because {}.", plain(why)));
    }
    if let Some(administrator) = &household.administrator {
        lines.put(format!("{}.", plain(administrator)));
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
    if let Some(why) = &household.household_untold {
        lines.put(plain(why));
    }
    for one in &household.household_noted {
        lines.put(format!("  {}: {}", plain(&one.target), plain(&one.because)));
    }
    if household.household_shut.is_none() {
        lines.put(format!(
            "{PASSWORDS} One changed since does not work any more."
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
    if let Some(why) = &household.untold {
        lines.put(plain(why));
    }
    if !household.stuck.is_empty() {
        lines.put("The media server stays stopped, because these could not be kept out:");
        lines.extend(stuck(&household.stuck));
    }
    lines.extend(coming(&household.back));
    lines
}

/// What choosing for one account follows with, or that it is done.
pub(super) fn chosen(report: &HouseholdChoice) -> Lines {
    let mut lines = Lines::default();
    let (name, said) = (plain(&report.name), plain(&report.said));
    let command = report.choice.command();
    let done = match report.choice {
        Choice::LetIn => "is let back in",
        Choice::KeepOut => "is kept out",
    };
    lines.put(format!("{said}."));
    lines.spaced(if report.done {
        format!("{name} {done}. Run {} to go on.", report.next)
    } else {
        format!(
            "Nothing has been changed. Run `lemonfiber {command} {name} --offer {}` to \
             go ahead.",
            report.offer
        )
    });
    lines
}

/// Everybody who comes back switched on, and that nobody can sign in yet.
fn coming(back: &[ComesBack]) -> Lines {
    let mut lines = Lines::default();
    if back.is_empty() {
        return lines;
    }
    lines.spaced("These accounts come back. Nobody can sign in until lemonfiber up:");
    for one in back {
        let administers = if one.administers {
            " administers the media server"
        } else {
            ""
        };
        lines.put(format!("  {}{administers}", plain(&one.name)));
    }
    lines.put("Keep somebody out before that with lemonfiber household keep-out <name>.");
    lines
}

/// Each account that could not be kept out, and whether it can be let back in.
fn stuck(stuck: &[StuckIn]) -> Lines {
    let mut lines = Lines::default();
    for one in stuck {
        let (name, why) = (plain(&one.name), plain(&one.why));
        let back = if one.may_return {
            format!(". Let them back in with lemonfiber household let-in {name}")
        } else {
            ". Their account may open without a password, so it is not let back in".to_owned()
        };
        lines.put(format!("  {name}: {why}{back}"));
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
        lines.put(format!("  {} {how}{again}", plain(&one.name)));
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
