//! What each of the core's own settings takes, as it is published beside the contract.

use std::ops::RangeInclusive;

use serde::Serialize;

use super::{
    unset, Unset, BACKUP_LIMIT, BACKUP_LIMITS, CLEANUP, CLEANUP_HELD, CLEANUP_ON, CODE_COUNTS,
    CORE, COUNTED, GUIDE_HOURS, UNLIMITED,
};
use crate::config::reaching::{SWITCHED_OFF, SWITCHED_ON};

/// Where the list is committed, relative to the repository root.
pub const CORE_SETTINGS_PATH: &str = "contract/core-settings.json";

/// One of the core's own settings, as it is published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoreSetting {
    /// Its name.
    pub name: &'static str,
    /// Each word it takes, and the numbers it takes as the first, `to` and the last; nothing where it takes a
    /// form of its own.
    pub takes: Vec<String>,
    /// What it holds where nothing is recorded, where that is a value.
    pub unset: Option<String>,
}

/// Every one of the core's own settings.
#[must_use]
pub fn core_settings() -> Vec<CoreSetting> {
    CORE.into_iter()
        .map(|(name, holds, _)| CoreSetting {
            name,
            takes: takes(name),
            unset: holds.written(),
        })
        .collect()
}

/// The whole numbers `name` takes, where it takes any.
fn numbers(name: &str) -> Option<RangeInclusive<u32>> {
    match name {
        GUIDE_HOURS => Some(crate::ports::service::GUIDE_HOURS),
        BACKUP_LIMIT => Some(BACKUP_LIMITS),
        _ => CODE_COUNTS
            .iter()
            .chain(&COUNTED)
            .find(|(counted, ..)| *counted == name)
            .map(|(_, _, range, _)| range.clone()),
    }
}

/// The words `name` takes, where it takes any.
fn words(name: &str) -> Vec<&'static str> {
    match name {
        BACKUP_LIMIT => vec![UNLIMITED],
        CLEANUP => vec![CLEANUP_ON, CLEANUP_HELD],
        crate::plex_link::SETTING => crate::plex_link::Mode::ALL
            .map(crate::plex_link::Mode::word)
            .to_vec(),
        _ if matches!(unset(name), Some(Unset::Switch(_))) => vec![SWITCHED_ON, SWITCHED_OFF],
        _ => Vec::new(),
    }
}

/// Everything `name` takes that is not a form of its own.
fn takes(name: &str) -> Vec<String> {
    let numbers = numbers(name).map(|range| format!("{} to {}", range.start(), range.end()));
    words(name)
        .into_iter()
        .map(str::to_owned)
        .chain(numbers)
        .collect()
}
