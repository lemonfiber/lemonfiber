//! A container engine whose answers change once something has happened.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_ports::docker::{
    Container, Engine, ExecOutput, Failure as EngineFailure, LogLine, LogQuery, Stats,
};
use tokio::sync::mpsc::Receiver;

/// An engine answering as `before` until `switched` holds, and as `after` from then on.
pub struct Switched {
    /// The engine that answers until `switched` holds.
    pub before: Arc<dyn Engine>,
    /// The engine that answers once it does.
    pub after: Arc<dyn Engine>,
    /// Whether the answers have changed, asked at each call.
    pub switched: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Switched {
    /// The engine answering now.
    fn now(&self) -> &dyn Engine {
        if (self.switched)() {
            self.after.as_ref()
        } else {
            self.before.as_ref()
        }
    }
}

#[async_trait]
impl Engine for Switched {
    async fn list(&self, project: &str) -> Result<Vec<Container>, EngineFailure> {
        self.now().list(project).await
    }

    async fn rootless(&self) -> Result<Option<bool>, EngineFailure> {
        self.now().rootless().await
    }

    async fn exec(&self, container: &str, argv: &[String]) -> Result<ExecOutput, EngineFailure> {
        self.now().exec(container, argv).await
    }

    async fn stats(&self, project: &str) -> Result<Receiver<(String, Stats)>, EngineFailure> {
        self.now().stats(project).await
    }

    async fn logs(
        &self,
        project: &str,
        services: &[String],
        query: LogQuery,
    ) -> Result<Receiver<LogLine>, EngineFailure> {
        self.now().logs(project, services, query).await
    }
}

#[cfg(test)]
mod tests;
