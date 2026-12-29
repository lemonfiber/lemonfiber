//! How a run ends: with its own answer, however long something it began still takes.

use std::future::Future;
use std::io::Write as _;
use std::process::ExitCode;
use std::time::Duration;

use tokio::runtime::Runtime;

/// How long a run that has its answer waits for what it began and nothing awaits: a read of a
/// drive that does not answer never ends. Whatever has to be on disk is awaited before.
pub(crate) const LET_GO: Duration = Duration::from_secs(5);

/// What `run` answers on `runtime`, with everything it said written out, and what is still
/// going on there let go of after `let_go`.
pub(crate) fn ended(
    runtime: Runtime,
    run: impl Future<Output = ExitCode>,
    let_go: Duration,
) -> ExitCode {
    let code = runtime.block_on(run);
    let _ = std::io::stdout().flush();
    runtime.shutdown_timeout(let_go);
    code
}

#[cfg(test)]
mod tests;
