//! The engine's own health check of a service a command tells up, as its entry writes it.

use lemonfiber_manifest::container::{Checked, INTERVAL_S, RETRIES, RUN_S};
use serde::Serialize;

use super::literal;

/// The word in front of a health check's command saying the engine runs it as written,
/// with no shell.
const EXEC: &str = "CMD";

/// The engine's own health check of a service: its command run as written, with no
/// shell, inside its container.
#[derive(Serialize)]
pub(super) struct Healthcheck {
    /// [`EXEC`], then the program and each argument.
    test: Vec<String>,
    /// How often it runs.
    interval: String,
    /// How long one run is given.
    timeout: String,
    /// How long a failing run does not count against it once it starts.
    start_period: String,
    /// How many runs failing in a row make it unhealthy.
    retries: u32,
}

impl Healthcheck {
    /// `checked`, each word written so Compose substitutes nothing in it.
    pub(super) fn of(checked: &Checked) -> Self {
        Self {
            test: std::iter::once(EXEC.to_owned())
                .chain(checked.command.iter().map(|word| literal(word)))
                .collect(),
            interval: format!("{INTERVAL_S}s"),
            timeout: format!("{RUN_S}s"),
            start_period: format!("{}s", checked.start_s),
            retries: RETRIES,
        }
    }
}
