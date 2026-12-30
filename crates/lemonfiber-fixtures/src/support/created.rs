//! A container engine holding each service as it was last created.

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::docker::{
    Container, Engine, ExecOutput, Failure as EngineFailure, Health, Lifecycle, LogLine, LogQuery,
    Stats,
};
use tokio::sync::mpsc::Receiver;

use super::Reporting;

/// One running service as it was created.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct One {
    /// The service.
    pub service: String,
    /// The entry it was created from, where its container names one.
    pub entry: Option<String>,
    /// The interface, the host's port and the container's of each port it publishes.
    pub published: Vec<(String, u16, u16)>,
}

/// An engine running each service as it was last [`create`](Self::create)d.
#[derive(Debug, Default)]
pub struct Created(Mutex<Vec<One>>);

impl Created {
    /// Hold `services`, and nothing it held before.
    pub fn create(&self, services: Vec<One>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = services;
    }

    /// Each service it runs, as it was created.
    #[must_use]
    pub fn running(&self) -> Vec<One> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Hold `service` no longer.
    pub fn stop(&self, service: &str) {
        self.create(
            self.running()
                .into_iter()
                .filter(|one| one.service != service)
                .collect(),
        );
    }

    /// An engine holding what this one runs.
    fn holding(&self) -> Reporting {
        let mut engine = Reporting::holding(&[], Lifecycle::Running, Health::Healthy);
        for one in self.running() {
            let ports: Vec<(&str, &str, u16, u16)> = one
                .published
                .iter()
                .map(|(address, host, inside)| {
                    (one.service.as_str(), address.as_str(), *host, *inside)
                })
                .collect();
            engine = engine.alongside(
                Reporting::holding(&[&one.service], Lifecycle::Running, Health::Healthy)
                    .forwarding(&ports)
                    .labelled(&one.service, one.entry.as_deref(), &[]),
            );
        }
        engine
    }
}

#[async_trait]
impl Engine for Created {
    async fn list(&self, project: &str) -> Result<Vec<Container>, EngineFailure> {
        self.holding().list(project).await
    }

    async fn exec(&self, container: &str, argv: &[String]) -> Result<ExecOutput, EngineFailure> {
        Reporting::absent().exec(container, argv).await
    }

    async fn stats(&self, project: &str) -> Result<Receiver<(String, Stats)>, EngineFailure> {
        Reporting::absent().stats(project).await
    }

    async fn logs(
        &self,
        project: &str,
        services: &[String],
        query: LogQuery,
    ) -> Result<Receiver<LogLine>, EngineFailure> {
        Reporting::absent().logs(project, services, query).await
    }
}

#[cfg(test)]
mod tests;
