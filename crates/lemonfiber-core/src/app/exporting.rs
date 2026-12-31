//! What the log viewer shows, or the lines a selection reads, redacted as a support
//! bundle is and written beside where the viewer was run or beneath the stack's directory.

use std::path::PathBuf;

use serde::Serialize;

pub use crate::bundle::UNREPLACED;
use crate::bundle::{prose, residual, run::knowing, Marks, Terms};
use crate::error::codes::bundle::{
    BUNDLE_LEAK, BUNDLE_NO_MARKS, BUNDLE_UNWRITTEN, NOWHERE_TO_KEEP,
};
use crate::error::{Problem, Remedy, State};
use crate::logs::viewer::Filter;
use crate::ports::docker::LogQuery;

use super::{Ctx, Exporting, Selecting};

/// What the export is called where a residual is found in it.
const EXPORT: &str = "the export";

/// Where an export went, or would have gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "LogsExported")]
pub struct Exported {
    /// The file: named relative to the directory the viewer was run in for what a viewer
    /// showed, and beneath the stack's directory for the lines the core read.
    pub path: String,
    /// Whether it only said where it would have written.
    pub rehearsed: bool,
    /// What can still be in it, as every surface says it.
    pub unreplaced: String,
}

pub(super) async fn exported(ctx: &Ctx, asked: Exporting) -> Result<Exported, Box<Problem>> {
    let (text, path) = match asked {
        Exporting::Shown { text, written } => (text, named(ctx, written)),
        Exporting::Selected(selecting) => (selected(ctx, &selecting).await?, kept(ctx)?),
    };
    let marks = Marks::new(ctx.seams.random.as_ref()).ok_or_else(|| Box::new(markless()))?;
    let known = knowing::known(ctx, Vec::new()).await;
    let unread: Vec<String> = known.unread().collect();
    let marks = marks.knowing(known.names());
    let terms = Terms::default();
    let unread: Vec<String> = unread
        .iter()
        .map(|gap| prose(gap, &marks, &terms))
        .collect();
    let mut said = prose(&text, &marks, &terms);
    said.push('\n');
    let told = [vec![UNREPLACED.to_owned()], unread].concat().join("\n");
    let said = format!("{told}\n\n{}", cleared(said, &terms)?);
    let shown = path.display().to_string();
    if ctx.dry_run {
        return Ok(Exported {
            path: shown,
            rehearsed: true,
            unreplaced: UNREPLACED.to_owned(),
        });
    }
    ctx.seams.filesystem.write(&path, &said).await;
    if ctx.seams.filesystem.read(&path).await.is_none() {
        return Err(Box::new(unwritten(&shown)));
    }
    Ok(Exported {
        path: shown,
        rehearsed: false,
        unreplaced: UNREPLACED.to_owned(),
    })
}

fn cleared(said: String, terms: &Terms) -> Result<String, Box<Problem>> {
    match residual(&[(EXPORT.to_owned(), said.clone())], terms) {
        Some(found) => Err(Box::new(leaking(found.line))),
        None => Ok(said),
    }
}

fn named(ctx: &Ctx, written: usize) -> PathBuf {
    let stamp = ctx
        .seams
        .clock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default();
    PathBuf::from(format!("{}-logs-{stamp}-{written}.txt", crate::PRODUCT))
}

/// The lines `selecting` reads that its filter keeps, each after the service that said it,
/// as a support bundle writes them.
async fn selected(ctx: &Ctx, selecting: &Selecting) -> Result<String, Box<Problem>> {
    let mut filter = Filter::default();
    if let Some(least) = selecting.least {
        filter = filter.at_least(least);
    }
    if let Some(text) = &selecting.text {
        filter = filter.containing(text);
    }
    let query = LogQuery::recent(selecting.tail);
    let mut arriving =
        crate::app::engine::logs(ctx, &selecting.forms, &selecting.services, query).await?;
    let mut held = Vec::new();
    while let Some(line) = arriving.recv().await {
        if filter.admits(&line) {
            held.push(crate::logs::attributed(&line.service, &line.line));
        }
    }
    Ok(held.join("\n"))
}

/// The file an export the core read is written as, beneath the stack's directory and
/// named for the second it was asked for.
fn kept(ctx: &Ctx) -> Result<PathBuf, Box<Problem>> {
    let exports = ctx
        .archives
        .as_ref()
        .map(|archives| archives.paths.exports())
        .ok_or_else(|| Box::new(nowhere()))?;
    Ok(exports.join(format!("{}-logs-{}.txt", crate::PRODUCT, ctx.seconds())))
}

fn nowhere() -> Problem {
    Problem::new(
        NOWHERE_TO_KEEP,
        "This run cannot write an export",
        "An export the core reads is written beneath the stack's directory, and this run \
         cannot say where that is. Nothing was written.",
        Remedy::new("Set a home directory for this user and run it again"),
    )
    .in_state(State::Guided)
}

fn markless() -> Problem {
    Problem::new(
        BUNDLE_NO_MARKS,
        "This machine would not provide the randomness an export needs",
        "Every replaced value carries a stand-in derived with randomness, and a stand-in \
         anyone can reproduce is a way back to the value it stands for. Nothing was written.",
        Remedy::new(
            "Report this: a machine that cannot produce random bytes is a fault in its own right",
        ),
    )
    .in_state(State::Guided)
}

fn leaking(line: usize) -> Problem {
    Problem::new(
        BUNDLE_LEAK,
        format!("Not written: line {line} still reads like a credential after redaction"),
        "An export is redacted as a support bundle is, and anything in one that still reads \
         like a key is treated as one. Nothing was written.",
        Remedy::new(
            "Report which line this names, so what it holds can be added to what is replaced",
        ),
    )
    .in_state(State::Guided)
}

fn unwritten(path: &str) -> Problem {
    Problem::new(
        BUNDLE_UNWRITTEN,
        format!("Could not write {path}"),
        "The export was written and could not be read back, so it is not said to be there.",
        Remedy::new("Run the viewer from a directory you can write to, then export again"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
