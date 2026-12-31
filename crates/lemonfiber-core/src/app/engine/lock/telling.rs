//! What an operation that holds the stack says as it goes on, each line of it a step finished.

use std::sync::Arc;

use async_trait::async_trait;

use super::Going;
use crate::ports::docker::LogLine;
use crate::ports::{Arrival, Narrator};

/// A narrator passing everything on to the one beside it, and saying in the claim that the
/// operation goes on with each line it says and each line of a pull.
pub(super) struct Telling {
    pub(super) beside: Arc<dyn Narrator>,
    pub(super) going: Arc<Going>,
}

#[async_trait]
impl Narrator for Telling {
    async fn say(&self, said: &str) {
        self.beside.say(said).await;
        self.going.went_on().await;
    }

    async fn waits(&self, waiting: Option<&str>) {
        self.beside.waits(waiting).await;
    }

    async fn pulled(&self, line: &str) {
        self.beside.pulled(line).await;
        self.going.went_on().await;
    }

    async fn logged(&self, line: &LogLine) {
        self.beside.logged(line).await;
    }

    async fn logs_opened(&self) {
        self.beside.logs_opened().await;
    }

    async fn arrived(&self, arrival: &Arrival<'_>) {
        self.beside.arrived(arrival).await;
    }

    async fn removed(&self, member: &str) {
        self.beside.removed(member).await;
    }
}
