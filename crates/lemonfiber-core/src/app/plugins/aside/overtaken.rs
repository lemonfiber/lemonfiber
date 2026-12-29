//! What a restore of everything does with an update that was cut off before it: the machine is
//! the backup's from then on, so nothing of that update is put back, and what it kept is
//! moved out of the way of every later act.

use serde::Serialize;

use super::mending::{begun, plugin_of};
use super::refused::unmoved;
use super::LEFT;
use crate::app::Ctx;
use crate::error::Problem;

/// What an update that was cut off kept, moved out of the way by a restore of everything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreSetAside")]
pub struct SetAside {
    /// The plugin whose update it was.
    pub plugin: String,
    /// The directory it is in now, which nothing reads and nothing takes away.
    pub at: String,
}

/// Move what each update that was cut off kept to a name nothing puts back, once a restore of
/// everything has landed.
///
/// # Errors
///
/// Where one could not be moved, naming it.
pub(crate) fn overtaken(ctx: &Ctx) -> Result<Vec<SetAside>, Box<Problem>> {
    let mut moved = Vec::new();
    super::unlaid(ctx);
    for from in begun(ctx) {
        let plugin = plugin_of(&from);
        let into = from.with_file_name(format!("{plugin}{LEFT}{}", ctx.stamp().seconds()));
        std::fs::rename(&from, &into).map_err(|why| Box::new(unmoved(&plugin, &from, &why)))?;
        moved.push(SetAside {
            plugin,
            at: into.display().to_string(),
        });
    }
    Ok(moved)
}

/// Everything a restore of everything moved out of the way that is still here, by where it is.
///
/// # Errors
///
/// Where the directory it lies in is there and cannot be read.
pub(crate) fn left_aside(ctx: &Ctx) -> std::io::Result<Vec<SetAside>> {
    let entries = match super::root(ctx).map(std::fs::read_dir) {
        None => return Ok(Vec::new()),
        Some(Err(why)) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Some(entries) => entries?,
    };
    let mut left: Vec<SetAside> = entries
        .flatten()
        .filter_map(|one| {
            let name = one.file_name().to_string_lossy().into_owned();
            let (plugin, _) = name.split_once(LEFT)?;
            Some(SetAside {
                plugin: plugin.to_owned(),
                at: one.path().display().to_string(),
            })
        })
        .collect();
    left.sort_by(|one, two| one.at.cmp(&two.at));
    Ok(left)
}

/// `refused`, a restore that failed once it had overwritten something, saying where what each
/// update that was cut off kept still is.
pub(crate) fn still_kept(ctx: &Ctx, mut refused: Box<Problem>) -> Box<Problem> {
    for at in begun(ctx) {
        refused.meaning = format!(
            "{} What an update of {} that was cut off kept is still in {}: restore again before \
             anything else, since any other command puts it back.",
            refused.meaning,
            plugin_of(&at),
            at.display()
        );
    }
    refused
}
