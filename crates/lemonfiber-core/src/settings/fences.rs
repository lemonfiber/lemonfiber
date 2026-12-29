use crate::error::codes::setting::{A_SECRET, NO_SUCH_SETTING, TAKEN_ELSEWHERE, UNWRITABLE_VALUE};
use crate::error::{Problem, Remedy};

use super::readers::Readers;
use super::{legacy, own};

/// The command that writes what Compose reads.
const SETS_CONFIG: &str = "lemonfiber config set";

/// The command that writes a setting.
const SETS_SETTINGS: &str = "lemonfiber settings set";

pub(crate) fn secret(name: &str) -> Problem {
    Problem::new(
        A_SECRET,
        format!("{name} is a secret, which is not written as a setting"),
        "Nothing was changed. A secret is entered where it is first needed and replaced at \
         the terminal, never repeated back or written here.",
        Remedy::new("Replace it at the terminal").with_detail(format!(
            "lemonfiber credentials --rotate {}",
            crate::shell::word(name)
        )),
    )
    .or_try(
        Remedy::new("Enter it where a service waits for it").with_detail(format!(
            "lemonfiber settings secret {}",
            crate::shell::word(name)
        )),
    )
}

pub(crate) fn settings_takes(name: &str, read: bool) -> Result<(), Box<Problem>> {
    if let Some(row) = legacy::keyed(name) {
        if row.secret {
            return Err(Box::new(secret(row.name)));
        }
        return Err(Box::new(unknown(name).or_try(
            Remedy::new(format!("{name} is held for the setting {}", row.name)).with_detail(
                format!(
                    "lemonfiber settings set {}=<value>",
                    crate::shell::word(row.name)
                ),
            ),
        )));
    }
    if legacy::named(name).is_some_and(|row| row.secret) {
        return Err(Box::new(secret(name)));
    }
    if own::is_configs(name) {
        return Err(Box::new(taken(
            name,
            SETS_CONFIG,
            format!("lemonfiber config set {} <value>", crate::shell::word(name)),
        )));
    }
    if let Some(held) = super::published_from(name) {
        return Err(Box::new(published(name, held)));
    }
    if read || own::is_core(name) {
        return Ok(());
    }
    Err(Box::new(unknown(name)))
}

pub(crate) fn config_takes(key: &str, writing: bool) -> Result<(), Box<Problem>> {
    match setting_of(key) {
        Some(name) if writing || own::is_core(key) => Err(Box::new(taken(
            name,
            SETS_SETTINGS,
            format!(
                "lemonfiber settings set {}=<value>",
                crate::shell::word(name)
            ),
        ))),
        _ => Ok(()),
    }
}

/// The name `settings set` writes `key` under, where the settings store keeps it rather
/// than the configuration.
pub(crate) fn setting_of(key: &str) -> Option<&str> {
    if own::is_core(key) {
        return Some(key);
    }
    legacy::keyed(key)
        .filter(|row| !row.secret)
        .map(|row| row.name)
}

pub(crate) fn valued(name: &str, value: &str) -> Result<(), Box<Problem>> {
    let why = if value.chars().any(char::is_control) {
        Some(format!(
            "{name} is written as one line, so its value may hold no line break or other \
             control character"
        ))
    } else if crate::outbound::behalf::switched(name).is_some()
        && !crate::outbound::behalf::CHOICES.contains(&value)
    {
        Some(format!(
            "{name} allows or refuses the host it names, and takes {}",
            crate::outbound::behalf::CHOICES.join(" or ")
        ))
    } else if value.is_empty() && (legacy::setting_key(name).is_some() || own::is_core(name)) {
        Some(format!(
            "{name} cannot hold an empty value; lemonfiber settings clear {} takes the \
             value away",
            crate::shell::word(name)
        ))
    } else {
        own::refusal(name, value)
    };
    why.map_or(Ok(()), |why| Err(Box::new(unwritable(name, &why))))
}

/// Refuse `value` for `name` where `readers` read it only to open something and it is
/// neither on nor off.
pub(crate) fn opens(readers: &Readers, name: &str, value: &str) -> Result<(), Box<Problem>> {
    if !readers.only_opens(name) {
        return Ok(());
    }
    own::switched(name, value)
        .map(|_| ())
        .map_err(|why| Box::new(unwritable(name, &why)))
}

/// Refuse `value` for `name` where `readers` read it as more addresses to answer at and it
/// names one that is none.
pub(crate) fn answers(readers: &Readers, name: &str, value: &str) -> Result<(), Box<Problem>> {
    super::answering::refusal(readers, name, value)
        .map_or(Ok(()), |why| Err(Box::new(unwritable(name, &why))))
}

fn unwritable(name: &str, why: &str) -> Problem {
    Problem::new(
        UNWRITABLE_VALUE,
        format!("That value cannot be written as {name}"),
        format!("{why}. Nothing was changed."),
        Remedy::new("Give the value in that form"),
    )
}

pub(crate) fn timed(
    scheduled: &[crate::scheduled::Scheduled],
    name: &str,
    value: &str,
) -> Result<(), Box<Problem>> {
    let Some(one) = crate::scheduled::reading(scheduled, name) else {
        return Ok(());
    };
    if value.trim().is_empty() || lemonfiber_manifest::schedule::Cron::parse(value).is_some() {
        return Ok(());
    }
    Err(Box::new(unwritable(
        name,
        &format!(
            "{name} names when {} runs, as a five-field cron expression or one of @hourly, \
             @daily, @weekly and @monthly, and {value} is none of them",
            one.service
        ),
    )))
}

fn published(name: &str, held: &str) -> Problem {
    let command = if own::is_core(held) {
        format!(
            "lemonfiber settings set {}=<value>",
            crate::shell::word(held)
        )
    } else {
        format!("lemonfiber config set {} <value>", crate::shell::word(held))
    };
    Problem::new(
        TAKEN_ELSEWHERE,
        format!("{name} is published from {held}"),
        format!(
            "Nothing was changed. The core publishes {name} to every service as {held} holds \
             it, so {held} is the one to change."
        ),
        Remedy::new(format!("Change {held}")).with_detail(command),
    )
}

/// `name` is written with `command`, as `typed` has it whole.
fn taken(name: &str, command: &str, typed: String) -> Problem {
    Problem::new(
        TAKEN_ELSEWHERE,
        format!("{name} is written with {command}"),
        "Nothing was changed. One name has one writer, and this one is the other command's.",
        Remedy::new(format!("Run {command}")).with_detail(typed),
    )
}

fn unknown(name: &str) -> Problem {
    Problem::new(
        NO_SUCH_SETTING,
        format!("nothing in this stack reads a setting called {name}"),
        "Nothing was changed. A setting is written only where a service reads it, or where \
         it is one of the core's own.",
        Remedy::new("List the settings").with_detail("lemonfiber settings"),
    )
}
