//! The services a command that starts, stops, restarts or updates names.

use super::Command;

impl Command {
    /// Every service it names to be started, stopped, restarted or updated.
    pub(crate) fn acted_on(&self) -> &[String] {
        match self {
            Self::Start { services, .. } => services,
            Self::Halt(halting) => &halting.services,
            Self::Restart(restarting) => &restarting.services,
            Self::Update(asked) => asked.service.as_slice(),
            _ => &[],
        }
    }
}
