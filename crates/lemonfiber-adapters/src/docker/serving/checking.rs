//! The engine's own health check of a container a command tells up, and what its last
//! run wrote.

use bollard::models::{ContainerInspectResponse, HealthConfig};
use lemonfiber_ports::serving::{Checked, Served, INTERVAL_S, RETRIES, RUN_S};

use super::engine;
use crate::docker::Daemon;

/// The word in front of a health check's command saying the engine runs it as written,
/// with no shell.
const EXEC: &str = "CMD";

/// How many nanoseconds the engine counts in a second.
const NANOS_A_SECOND: i64 = 1_000_000_000;

/// What the last run of the container's own health check wrote.
pub(in crate::docker) async fn checked(daemon: &Daemon, served: &Served) -> String {
    let Ok(docker) = engine(daemon).await else {
        return String::new();
    };
    docker
        .inspect_container(&served.container, None)
        .await
        .map(|inspected| last_checked(&inspected))
        .unwrap_or_default()
}

/// What the last run of an inspected container's own health check wrote, with how it
/// exited.
pub(in crate::docker) fn last_checked(inspected: &ContainerInspectResponse) -> String {
    let last = inspected
        .state
        .as_ref()
        .and_then(|state| state.health.as_ref())
        .and_then(|health| health.log.as_ref())
        .and_then(|log| log.last());
    let Some(last) = last else {
        return String::new();
    };
    let output = last.output.as_deref().unwrap_or_default().trim_end();
    match last.exit_code {
        Some(code) => format!("exited {code}: {output}"),
        None => output.to_owned(),
    }
}

/// The engine's own health check for `checked`: its command run as written, with no shell.
pub(super) fn health_check(checked: &Checked) -> HealthConfig {
    let nanos = |seconds: u32| i64::from(seconds) * NANOS_A_SECOND;
    HealthConfig {
        test: Some(
            std::iter::once(EXEC.to_owned())
                .chain(checked.command.iter().cloned())
                .collect(),
        ),
        interval: Some(nanos(INTERVAL_S)),
        timeout: Some(nanos(RUN_S)),
        retries: Some(i64::from(RETRIES)),
        start_period: Some(nanos(checked.start_s)),
        start_interval: None,
    }
}
