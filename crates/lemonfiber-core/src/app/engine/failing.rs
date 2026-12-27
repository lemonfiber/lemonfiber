//! What Compose said where a command it ran did not succeed.

use crate::app::Ctx;
use crate::ports::process::Output;

/// How many of the last lines Compose wrote are said: past its account of what failed, and
/// short of everything it did before that.
const LAST: usize = 20;

/// The last lines of what `output` says, each value the secret store holds withheld: on
/// standard error, or on standard output where that is empty. Nothing where the command
/// succeeded or said nothing.
pub(super) fn said(ctx: &Ctx, output: &Output) -> Option<String> {
    if output.succeeded() {
        return None;
    }
    let written = [&output.stderr, &output.stdout]
        .into_iter()
        .find(|written| !written.trim().is_empty())?;
    let lines: Vec<&str> = written
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect();
    let last = lines
        .iter()
        .skip(lines.len().saturating_sub(LAST))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let held = super::first::withheld::held(ctx);
    Some(super::first::withheld::text(held.as_deref(), &last))
}

#[cfg(test)]
mod tests;
