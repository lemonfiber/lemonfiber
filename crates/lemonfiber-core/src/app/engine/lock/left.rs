//! What a stopped operation may have left running, as the claim on the stack names it.

use std::path::Path;

use crate::app::Ctx;
use crate::ports::process::{Survivor, Traced};

/// What a line naming one begins with.
const LEFT: &str = "left";

/// The program that keeps a connection open for the next command after the one that opened it
/// has ended, which changes nothing by itself.
const CONNECTION: &str = "ssh";

/// Those of `traced` that can change the stack, which is any but a connection kept open.
pub(super) fn working(traced: &Traced) -> Vec<Survivor> {
    let running = traced.running.iter();
    running
        .filter(|one| one.name != CONNECTION)
        .cloned()
        .collect()
}

/// `written`, a claim, naming each of `left` after what it says already.
pub(super) fn naming(written: &str, left: &[Survivor]) -> String {
    let lines = left.iter().map(|one| {
        let name: String = one.name.split_whitespace().collect::<Vec<_>>().join(" ");
        format!("{LEFT} {} {} {} {name}", one.pid, one.started, one.booted)
    });
    let claim = written.lines().take(3).map(str::to_owned);
    claim.chain(lines).collect::<Vec<_>>().join("\n")
}

/// Each process `claim` names as one that may still run.
pub(super) fn named(claim: &str) -> Vec<Survivor> {
    claim.lines().skip(3).filter_map(read).collect()
}

/// The process `line` names, where it names one.
fn read(line: &str) -> Option<Survivor> {
    let mut words = line.splitn(5, ' ');
    let ours = words.next()? == LEFT;
    let (pid, started) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    let booted = words.next()?.parse().ok()?;
    let name = words.next().unwrap_or_default().to_owned();
    ours.then_some(Survivor {
        pid,
        started,
        name,
        booted,
    })
}

/// Each process the claim at `path` names that still runs.
pub(super) async fn standing(ctx: &Ctx, path: &Path) -> Vec<Survivor> {
    let claim = ctx.seams.filesystem.read(path).await.unwrap_or_default();
    let named = named(&claim);
    if named.is_empty() {
        return named;
    }
    ctx.seams.runner.standing(&named).await
}

/// `left` in one breath: each by its name and number.
pub(crate) fn listed(left: &[Survivor]) -> String {
    let each = left
        .iter()
        .map(|one| format!("{} (process {})", one.name, one.pid));
    each.collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;
