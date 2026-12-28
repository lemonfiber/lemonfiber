//! The commands this machine keeps running, started again once what they read as they started
//! was replaced beneath them.

use serde::Serialize;

use crate::app::command::{Hostable, HOSTABLE};
use crate::app::Ctx;
use crate::error::Diagnose as _;
use crate::ports::hosting::{Cadence, Held, Hosted, Standing};

use super::meant_to_end;

/// A command of lemonfiber's own that goes on with the settings and the certificate it started
/// with, until it is started again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "OutdatedCommand")]
pub struct Outdated {
    /// What lemonfiber calls it: `ui` for the web console, and otherwise the name it is hosted
    /// under.
    pub name: String,
    /// The command that starts it again.
    pub command: String,
    /// Why lemonfiber did not start it again itself, where it tried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What became of the commands that ran while lemonfiber's own settings were replaced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Renewed {
    /// Each that was started again, by name.
    pub(crate) restarted: Vec<String>,
    /// Each that goes on as it was.
    pub(crate) outdated: Vec<Outdated>,
}

/// Start each command this machine keeps running again, as it is installed, so it reads what
/// stands now.
pub(crate) async fn renewed(ctx: &Ctx) -> Renewed {
    let mut renewed = Renewed::default();
    for (what, held) in running(ctx).await {
        let name = what.name().to_owned();
        let Some(hosted) = again(ctx, what, held) else {
            renewed.outdated.push(outdated(what, None));
            continue;
        };
        match ctx.seams.hosting.place(&hosted).await {
            Ok(_) => renewed.restarted.push(name),
            Err(failure) => {
                let why = failure.problem().summary.to_string();
                renewed.outdated.push(outdated(what, Some(why)));
            }
        }
    }
    renewed
}

/// Each command this machine keeps running that goes on as it was, none started again.
pub(crate) async fn standing_on(ctx: &Ctx) -> Vec<Outdated> {
    let running = running(ctx).await;
    running
        .into_iter()
        .map(|(what, _)| outdated(what, None))
        .collect()
}

/// The web console, which nothing but whoever started it starts again.
pub(crate) fn console() -> Outdated {
    Outdated {
        name: "ui".to_owned(),
        command: "lemonfiber ui".to_owned(),
        why: None,
    }
}

/// Each command that goes on once started and runs now, with what is installed for it.
async fn running(ctx: &Ctx) -> Vec<(Hostable, Held)> {
    let mut running = Vec::new();
    for what in HOSTABLE.into_iter().filter(|what| !what.runs_once()) {
        let held = ctx.seams.hosting.standing(what.name()).await;
        running.extend(
            held.ok()
                .filter(|held| held.standing == Standing::Running)
                .map(|held| (what, held)),
        );
    }
    running
}

/// `what` to be placed as `held` says it is installed, where that names its program and where
/// its words go.
fn again(ctx: &Ctx, what: Hostable, held: Held) -> Option<Hosted> {
    Some(Hosted {
        name: what.name().to_owned(),
        program: held.program?.at,
        arguments: held.arguments,
        output: held.output?,
        about: what.guarantees().to_owned(),
        cadence: Cadence::Kept,
        ends: meant_to_end(ctx, what),
    })
}

/// `what` as one that goes on as it was, for `why`.
fn outdated(what: Hostable, why: Option<String>) -> Outdated {
    Outdated {
        name: what.name().to_owned(),
        command: format!("lemonfiber hosting install {}", what.name()),
        why,
    }
}

#[cfg(test)]
mod tests;
