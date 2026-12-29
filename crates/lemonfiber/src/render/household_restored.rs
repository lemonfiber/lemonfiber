//! What a restore of the household's accounts will do and did for the people in them: whom it
//! keeps out, who has to be invited again, and what could not be told.

use lemonfiber_core::model::{
    HouseholdAfterRestore, HouseholdForetold, HouseholdRestored, HouseholdToldBy, KeptOut,
    KeptOutHow,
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
        lines.spaced(plain(shut));
    }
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
