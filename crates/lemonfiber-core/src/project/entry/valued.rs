//! What each variable of an entry's environment is written as.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::{answering, choices, Setting, Value};

use super::{Unit, Values};

/// What one variable is written as, or nothing where it has no value to write: a secret,
/// an address nothing fills, or a setting whose needs the other settings leave unmet.
pub(super) fn valued(unit: &Unit<'_>, value: &Value, values: &Values<'_>) -> Option<String> {
    match value {
        Value::Constant(constant) => Some(constant.text()),
        Value::Setting(setting) if setting.reached_at => {
            let named = set(unit.env, setting, values.setting)?;
            Some(answering::written(&(values.reached)(unit), &named))
        }
        Value::Setting(setting) => set(unit.env, setting, values.setting),
        Value::Url(url) => (values.address)(unit.id, url),
        Value::Secret(_) => None,
    }
}

/// What the reference `setting` is written as in a service whose environment is `env`,
/// `given` answering the value each setting is given: its default where it is given none,
/// and nothing where its needs are unmet.
pub(crate) fn set(
    env: &BTreeMap<String, Value>,
    setting: &Setting,
    given: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    met(env, &setting.needs, given)
        .then(|| given(&setting.setting).unwrap_or_else(|| setting.default.text()))
}

/// Whether `needs` is met in a service whose environment is `env`, `given` answering the
/// value each setting is given and its default holding where it is given none.
pub(crate) fn met(
    env: &BTreeMap<String, Value>,
    needs: &choices::Needs,
    given: &dyn Fn(&str) -> Option<String>,
) -> bool {
    choices::met(needs, &|named| {
        given(named).or_else(|| choices::defaulted(env, named))
    })
}
