use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::secrets::{Moving, Secrets};
use super::undoing::Undone;
use crate::config::paths::SECRETS;
use crate::config::store::Failure;

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Settings {
    #[serde(default)]
    values: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    filed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    stack_filed: bool,
}

impl Settings {
    /// The settings at `path`, with each the secret store beside it keeps for them.
    pub(crate) fn at(path: &Path) -> Result<Self, Failure> {
        let mut settings: Self = super::kept::read(path)?;
        settings.moved(&moving(path));
        Ok(settings)
    }

    fn moved(&mut self, moving: &Moving) {
        for (name, value) in moving {
            match value {
                Some(value) => self.values.insert(name.clone(), value.clone()),
                None => self.values.remove(name),
            };
        }
    }

    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// `value` kept under `name` in memory, where nothing is kept under it yet.
    pub(crate) fn planned(&mut self, name: &str, value: &str) {
        self.values
            .entry(name.to_owned())
            .or_insert_with(|| value.to_owned());
    }

    pub(crate) const fn is_filed(&self) -> bool {
        self.filed
    }

    pub(crate) const fn is_stack_filed(&self) -> bool {
        self.stack_filed
    }

    fn resettled(&mut self, name: &str, value: Option<&str>, wrote: Option<&str>) -> Undone {
        let holds = self.value(name);
        if holds == value {
            return Undone::Done;
        }
        if holds != wrote {
            return Undone::TheirsNow;
        }
        match value {
            Some(value) => self.values.insert(name.to_owned(), value.to_owned()),
            None => self.values.remove(name),
        };
        Undone::Done
    }
}

/// Each setting the secret store beside `path` keeps until this store holds it.
fn moving(path: &Path) -> Moving {
    Secrets::at(&path.with_file_name(SECRETS))
        .map(|secrets| secrets.moving().clone())
        .unwrap_or_default()
}

/// Write each setting the secret store beside `path` keeps for this one into it, and let go
/// of them there. Until then every reading of the settings answers them all the same.
///
/// # Errors
///
/// Where either store cannot be read or written.
pub(crate) fn settled(path: &Path) -> Result<(), Failure> {
    let moving = moving(path);
    if moving.is_empty() {
        return Ok(());
    }
    super::kept::changed(path, &mut |settings: &mut Settings| {
        settings.moved(&moving);
        Ok(())
    })?;
    super::secrets::settled(&path.with_file_name(SECRETS), &moving)
}

/// Carry out `change` on the settings at `path`, once they hold what the secret store beside
/// them keeps for them.
fn changed(
    path: &Path,
    change: &mut dyn FnMut(&mut Settings) -> Result<(), Failure>,
) -> Result<(), Failure> {
    settled(path)?;
    super::kept::changed(path, change)
}

pub(crate) fn recorded(
    path: &Path,
    changing: &BTreeMap<&str, Option<&str>>,
) -> Result<(), Failure> {
    changed(path, &mut |settings: &mut Settings| {
        for (name, value) in changing {
            match value {
                Some(value) => settings
                    .values
                    .insert((*name).to_owned(), (*value).to_owned()),
                None => settings.values.remove(*name),
            };
        }
        Ok(())
    })
}

pub(crate) fn marked_filed(path: &Path) -> Result<(), Failure> {
    changed(path, &mut |settings: &mut Settings| {
        settings.filed = true;
        Ok(())
    })
}

pub(crate) type Filing<'a> = (&'a str, &'a str);

pub(crate) fn filed(
    path: &Path,
    filing: &[Filing<'_>],
    journalled: &dyn Fn(&[Filing<'_>]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    changed(path, &mut |settings: &mut Settings| {
        let absent: Vec<Filing<'_>> = filing
            .iter()
            .copied()
            .filter(|(name, _)| settings.value(name).is_none())
            .collect();
        journalled(&absent)?;
        for (name, value) in absent {
            settings.values.insert(name.to_owned(), value.to_owned());
        }
        Ok(())
    })
}

pub(crate) fn marked_stack_filed(path: &Path) -> Result<(), Failure> {
    changed(path, &mut |settings: &mut Settings| {
        settings.stack_filed = true;
        Ok(())
    })
}

pub(crate) fn forgotten(path: &Path, namespace: &str) -> Result<(), Failure> {
    changed(path, &mut |settings: &mut Settings| {
        settings.values.retain(|name, _| {
            !super::in_namespace(name, namespace)
                && crate::outbound::behalf::switched(name)
                    .is_none_or(|(plugin, _)| plugin != namespace)
        });
        Ok(())
    })
}

pub(crate) fn resettled(
    path: &Path,
    name: &str,
    value: Option<&str>,
    wrote: Option<&str>,
    filed: &dyn Fn(&str) -> Result<(), Failure>,
) -> Result<Undone, Failure> {
    let mut undone = Undone::Done;
    changed(path, &mut |settings: &mut Settings| {
        let holds = settings.value(name).map(str::to_owned);
        undone = settings.resettled(name, value, wrote);
        if let (Undone::Done, Some(holds), None) = (&undone, holds, value) {
            filed(&holds)?;
        }
        Ok(())
    })?;
    Ok(undone)
}
