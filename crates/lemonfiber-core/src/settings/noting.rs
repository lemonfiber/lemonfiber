//! A setting of the core's own that an act of another subject records.

use super::recorded::Recorded;
use crate::app::Ctx;
use crate::config::paths::SETTINGS;
use crate::error::{Diagnose, Problem};
use crate::journal::{Change, Kind};
use crate::model::SettingDefault;

/// Record `value` for the core's own setting `name`, or clear it, journalled first so it can be
/// undone. Nothing is written where it holds that already.
///
/// # Errors
///
/// Where the journal or the settings could not be written.
pub(crate) fn noted(ctx: &Ctx, name: &str, value: Option<&str>) -> Result<(), Box<Problem>> {
    let previous = Recorded::of(ctx).value(name).map(str::to_owned);
    if previous.as_deref() == value {
        return Ok(());
    }
    let (Some(env), Some(paths)) = (
        ctx.settings.env_file.as_deref(),
        crate::app::targets::layout(ctx),
    ) else {
        return Err(Box::new(crate::config::store::Failure::Nowhere.problem()));
    };
    let change = Change {
        at: ctx.stamp(),
        operation: super::OPERATION.to_owned(),
        target: name.to_owned(),
        kind: Kind::Setting {
            name: name.to_owned(),
            previous,
            current: value.map(str::to_owned),
            filed: None,
            default: Some(SettingDefault::Nothing),
        },
    };
    crate::app::recover::journalled(&paths.journal(), &[change])
        .map_err(|failure| Box::new(failure.problem()))?;
    super::store::recorded(&env.with_file_name(SETTINGS), &[(name, value)].into())
        .map_err(|failure| Box::new(failure.problem()))
}
