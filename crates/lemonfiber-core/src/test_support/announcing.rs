//! An announce watcher that holds what it is told, answering as its adapter does.

use std::sync::Arc;

use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_fixtures::announcing::Watched;
use lemonfiber_fixtures::http::Fake;

use super::adapted::{operation, responded};
use crate::ports::http::{Request, Response};

/// `watcher`, asked over its contract.
pub(crate) fn serving(watcher: &Arc<Watched>) -> Arc<Fake> {
    let watcher = Arc::clone(watcher);
    Fake::handing(move |request| {
        let watcher = Arc::clone(&watcher);
        Box::pin(async move { Ok(answered(&watcher, &request).await) })
    })
}

/// What the adapter in front of `watcher` answers the operation `request` asks.
async fn answered(watcher: &Watched, request: &Request) -> Response {
    let body = request.body.as_deref().unwrap_or_default().as_bytes();
    let asked = operation(request, announce::CAPABILITY, announce::MAJOR).unwrap_or_default();
    responded(announce::dispatch(watcher, asked, body).await)
}
