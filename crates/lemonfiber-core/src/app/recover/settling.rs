//! A setting, a secret or a plugin's grant put back where the reversal finds it.

use std::path::Path;

use crate::config::store;
use crate::plugin::Grant;
use crate::settings::undoing;

use super::{Fault, Step};

/// Give `plugin` the grant back, or end it, in the register beside `env_file`.
pub(super) fn regranted(
    env_file: &Path,
    plugin: &str,
    grant: &Grant,
    give: bool,
) -> Result<Step, Fault> {
    let at = env_file.with_file_name(crate::config::paths::PLUGINS);
    let mut register: crate::plugin::Register = super::super::record::kept(Some(&at));
    if !register.regrant(plugin, grant, give) {
        return Ok(Step::Done);
    }
    store::write(&at, &register.to_json().unwrap_or_default()).map_err(Fault::Store)?;
    Ok(Step::Done)
}

/// What undoing the setting or secret `name` came to, as `left` where it was left as it is.
pub(super) fn settled(
    name: &str,
    undone: Result<undoing::Undone, store::Failure>,
    left: fn(String) -> Step,
) -> Result<Step, Fault> {
    Ok(if undone.map_err(Fault::Store)? == undoing::Undone::Done {
        Step::Done
    } else {
        left(name.to_owned())
    })
}
