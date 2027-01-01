//! The upstream's first run, performed through its adapter as the seed performs it.

use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_contract::adapter::{UPSTREAM_PASSWORD, UPSTREAM_USERNAME};

use super::super::served::POLL;
use super::tapped::Tapped;
use super::{Asking, Reached, filling};
use crate::ports::http::{Http, Response};

impl Asking<'_> {
    /// The upstream's first run, performed through the adapter as the seed performs it,
    /// tried again while the upstream is not answering within the recorder's patience; the
    /// administrator's password it left in the adapter's `upstream.json`, and the last
    /// answer the adapter gave to each address the first run asked.
    pub(super) async fn first_run(
        &self,
        reached: &Reached,
    ) -> Result<(String, BTreeMap<String, Response>), String> {
        let tapped = Arc::new(Tapped::through(Arc::clone(&reached.adapter)));
        let source = lemonfiber_contract::capabilities::identity::source::Adapter(
            self.contracted(Arc::clone(&tapped) as Arc<dyn Http>, &reached.base),
        );
        let keep = |password: &str| {
            filling::handed_over(
                self.held,
                &[
                    (
                        UPSTREAM_USERNAME.to_owned(),
                        crate::config::MEDIA_SERVER_ADMIN_USER.to_owned(),
                    ),
                    (UPSTREAM_PASSWORD.to_owned(), password.to_owned()),
                ],
            )
        };
        let until = tokio::time::Instant::now() + self.recorder.patience;
        loop {
            match crate::seed::wire_media_server_admin(
                &source,
                self.recorder.random,
                crate::seed::Left::default(),
                false,
                &keep,
            )
            .await
            {
                Err(crate::seed::State::Skipped { reason })
                    if reason == crate::seed::NOT_ANSWERING
                        && tokio::time::Instant::now() < until =>
                {
                    tokio::time::sleep(POLL).await;
                }
                left => {
                    return left
                        .map(|password| (password, tapped.heard()))
                        .map_err(unfinished);
                }
            }
        }
    }
}

/// Why a first run that left the upstream without its administrator did.
pub(super) fn unfinished(state: crate::seed::State) -> String {
    match state {
        crate::seed::State::Skipped { reason } => reason,
        crate::seed::State::Failed { detail } => detail,
        other => format!("{other:?}"),
    }
}
