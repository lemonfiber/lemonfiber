use std::collections::BTreeMap;

use lemonfiber::cli::{Given, SettingsCommand};
use lemonfiber_core::app::{Command, Entered, Settling};

/// What a settings command asks for, the value of each secret read through `entered`, which is
/// asked with every secret's name and answers their values in that order.
pub(crate) fn settings(
    change: Option<SettingsCommand>,
    entered: &dyn Fn(&[String]) -> Vec<String>,
) -> Command {
    Command::Settings(match change {
        None => Settling::Read,
        Some(SettingsCommand::Set { given, offer }) => set(given, offer, entered),
        Some(SettingsCommand::Clear { settings, offer }) => Settling::Clear {
            settings,
            agreement: offer,
        },
        Some(SettingsCommand::Secret { secret }) => Settling::Secret {
            value: Entered::new(entered(std::slice::from_ref(&secret)).concat()),
            secret,
        },
    })
}

/// The change `given` asks for, the value of each secret it names asked for only where `offer`
/// answers one: the reading before it needs none.
fn set(
    given: Vec<Given>,
    offer: Option<String>,
    entered: &dyn Fn(&[String]) -> Vec<String>,
) -> Settling {
    let mut values = BTreeMap::new();
    let mut named = Vec::new();
    for one in given {
        match one {
            Given::Setting(setting, value) => {
                values.insert(setting, value);
            }
            Given::Secret(secret) => named.push(secret),
        }
    }
    let read = if offer.is_some() && !named.is_empty() {
        entered(&named)
    } else {
        Vec::new()
    };
    let mut read = read.into_iter().map(Entered::new);
    Settling::Set {
        values,
        secrets: named
            .into_iter()
            .map(|secret| (secret, read.next()))
            .collect(),
        agreement: offer,
    }
}

/// `given` as `many` lines, each without its line ending, and whatever is past them left on the
/// last, which no secret is held as and so is refused rather than dropped.
pub(crate) fn parted(given: &str, many: usize) -> Vec<String> {
    given
        .strip_suffix('\n')
        .unwrap_or(given)
        .splitn(many, '\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .collect()
}

#[cfg(test)]
mod tests;
