//! The metrics store as a renderer reads it: the key minted for it taken first, then a
//! query, or a read of the labels and series held, asked as Prometheus' HTTP API asks one,
//! answered over every target's kept days.

use std::net::IpAddr;

use lunarlight_promql::{Api, Endpoint, Reply};
use serde::Serialize;

use crate::app::Ctx;
use crate::error::Problem;
use crate::model::Octets;

/// A query the renderer asked, with the key it presented and where it came from.
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    /// The key the renderer presented.
    pub presented: String,
    /// The address it came from, where it came over a socket.
    pub from: Option<IpAddr>,
    /// Which of Prometheus' reads it asked.
    pub endpoint: Endpoint,
    /// What follows the `?` of the address it asked at.
    pub query: String,
    /// The form it posted; empty where it posted none.
    pub form: Vec<u8>,
}

impl std::fmt::Debug for Asked {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Asked")
            .field("presented", &"withheld")
            .field("from", &self.from)
            .field("endpoint", &self.endpoint)
            .field("query", &self.query)
            .field("form", &String::from_utf8_lossy(&self.form))
            .finish()
    }
}

/// A query's answer as Prometheus' HTTP API writes it: the status it is answered with, and
/// its JSON, a success or a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Queried {
    /// The HTTP status it is answered with.
    pub status: u16,
    /// Its JSON, handed over as it is.
    pub octets: Octets,
}

/// Whether `presented` is the key the renderer was minted, in a time that says nothing of how
/// much of it is right. A digest that cannot be read holds no key.
pub(crate) fn holds(ctx: &Ctx, presented: &str) -> bool {
    super::renderer::holds(ctx, presented)
}

/// What `asked` answers, where its key is the renderer's: a success, or a refusal as
/// Prometheus refuses the query.
///
/// # Errors
///
/// Where the key is not the renderer's, or wrong keys have earned a wait.
pub async fn answered(ctx: &Ctx, asked: Asked) -> Result<Queried, Box<Problem>> {
    super::renderer::admitted(ctx, &asked.presented, asked.from).await?;
    let api = Api::new(super::reading::engine(ctx));
    let reply = super::reading::apart(async move {
        api.answer(&asked.endpoint, &asked.query, &asked.form).await
    })
    .await;
    Ok(Queried {
        status: reply.status,
        octets: Octets {
            media_type: Reply::CONTENT_TYPE,
            bytes: reply.body.into_bytes(),
        },
    })
}
