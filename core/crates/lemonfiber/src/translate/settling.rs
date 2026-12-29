use lemonfiber::cli::SettingsCommand;
use lemonfiber_core::app::{Command, Entered, Settling};

/// What a settings command asks for, a secret's value read through `entered`, which is
/// asked with the secret's name.
pub(crate) fn settings(
    change: Option<SettingsCommand>,
    entered: &dyn Fn(&str) -> String,
) -> Command {
    Command::Settings(match change {
        None => Settling::Read,
        Some(SettingsCommand::Set { values, offer }) => Settling::Set {
            values: values.into_iter().collect(),
            agreement: offer,
        },
        Some(SettingsCommand::Clear { settings, offer }) => Settling::Clear {
            settings,
            agreement: offer,
        },
        Some(SettingsCommand::Secret { secret }) => Settling::Secret {
            value: Entered::new(entered(&secret)),
            secret,
        },
    })
}

#[cfg(test)]
mod tests;
