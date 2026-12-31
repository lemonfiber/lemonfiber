use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::undoing::Undone;
use crate::config::store::Failure;

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Settings {
    #[serde(default)]
    values: BTreeMap<String, String>,
}

impl Settings {
    pub(crate) fn at(path: &Path) -> Result<Self, Failure> {
        super::kept::read(path)
    }

    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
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

pub(crate) fn recorded(
    path: &Path,
    changing: &BTreeMap<&str, Option<&str>>,
) -> Result<(), Failure> {
    super::kept::changed(path, &mut |settings: &mut Settings| {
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

pub(crate) fn forgotten(path: &Path, namespace: &str) -> Result<(), Failure> {
    super::kept::changed(path, &mut |settings: &mut Settings| {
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
) -> Result<Undone, Failure> {
    let mut undone = Undone::Done;
    super::kept::changed(path, &mut |settings: &mut Settings| {
        undone = settings.resettled(name, value, wrote);
        Ok(())
    })?;
    Ok(undone)
}
