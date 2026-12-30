//! A transport over another that tells a test of each request before it is answered.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_ports::http::{Http, Request, Response, Unreachable};

/// What is told of each request.
type Told = Box<dyn Fn(&Request) + Send + Sync>;

/// The transport `server`, each request to it told first.
pub struct Watching {
    /// What answers.
    server: Arc<dyn Http>,
    /// What is told.
    told: Told,
}

impl Watching {
    /// `server`, with `told` called with each request before it answers.
    #[must_use]
    pub fn over(server: Arc<dyn Http>, told: impl Fn(&Request) + Send + Sync + 'static) -> Self {
        Self {
            server,
            told: Box::new(told),
        }
    }
}

#[async_trait]
impl Http for Watching {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        (self.told)(request);
        self.server.send(request).await
    }
}
