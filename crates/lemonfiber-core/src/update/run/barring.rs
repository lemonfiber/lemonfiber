//! What stands in the way of the whole update: a service the plugins on offer bring that
//! would start on data it does not take.
//!
//! The parts a release brings are made for each other, so an update that cannot take one of
//! them takes none, and names every one that stands in the way in one answer.

use serde::Serialize;

use super::moving::Read;
use super::{Asked, Report, Standing};
use crate::app::dating;
use crate::app::Ctx;
use crate::model::InTheWay;
use crate::plugin::Installed;
use crate::update::Change;

/// What brings an update that something stood in the way of, once nothing does.
const AGAIN: [&str; 3] = ["lemonfiber", "update", "stack"];

/// The version of a plugin an update would put on, by the plugin's id.
type Pinned = fn(&str) -> Option<Installed>;

/// What stands in the way of an update.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Barring {
    /// Each service that would start on data of a version it does not take, with how to go on
    /// with its data and without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_the_way: Vec<InTheWay>,
    /// The command to run once nothing stands in the way, word by word.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<String>,
}

/// Each service a plugin on offer in `read` brings that would start on data it does not take,
/// and what to run once none does.
pub(super) async fn barring(ctx: &Ctx, read: &[Read]) -> Barring {
    over(ctx, read, crate::app::plugins::as_this_build_pins).await
}

/// [`barring`], each plugin on offer being what `pinned` says of it.
async fn over(ctx: &Ctx, read: &[Read], pinned: Pinned) -> Barring {
    let in_the_way = in_the_way(ctx, read, pinned).await;
    let then = if in_the_way.is_empty() {
        Vec::new()
    } else {
        AGAIN.iter().map(|word| (*word).to_owned()).collect()
    };
    Barring { in_the_way, then }
}

/// What an update answers that takes nothing over `barring`: failed where it was `asked` to
/// act, and on offer where it was read.
pub(super) fn barred(
    changes: Vec<Change>,
    barring: Barring,
    read: &[Read],
    asked: &Asked,
) -> Report {
    Report {
        state: if asked.confirm {
            Standing::Failed
        } else {
            Standing::UpdatesAvailable
        },
        barring,
        moves: read.iter().map(|one| one.offered.clone()).collect(),
        ..Report::proposed(changes, Vec::new(), asked.confirm)
    }
}

/// Each service a plugin on offer in `read` brings that would start on data it does not take.
async fn in_the_way(ctx: &Ctx, read: &[Read], pinned: Pinned) -> Vec<InTheWay> {
    let Some(stack) = crate::app::project::directory(ctx) else {
        return Vec::new();
    };
    let installed = crate::app::plugins::read_or_empty(ctx);
    let mut found = Vec::new();
    for one in read {
        let Some(would) = pinned(&one.offered.plugin) else {
            continue;
        };
        let was = installed
            .installed()
            .iter()
            .find(|held| held.plugin == would.plugin);
        let barred = dating::barred(ctx, &would, was, &stack).await;
        found.extend(barred.iter().map(dating::in_the_way));
    }
    found
}

#[cfg(test)]
mod tests;
