//! A dialect and a server for the kit's own tests.

use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;

use crate::client::{Dialect, Server};
use crate::credential::Credential;

pub(crate) const BASE: &str = "http://server:8096";

pub(crate) const SIGNED_IN: &str = r#"{"AccessToken":"token-1","User":{"Id":"admin-1"}}"#;

pub(crate) const SIGNED_IN_AGAIN: &str = r#"{"AccessToken":"token-2","User":{"Id":"admin-1"}}"#;

pub(crate) struct Spoken;

impl Dialect for Spoken {
    const SERVICE: &str = "spoken";
    const NAME: &str = "Spoken";
    const SIGNING_IN_HEADER: &str = "X-Signing-In";
    const TOKEN_HEADER: &str = "X-Token";

    fn signing_in(device: &str) -> String {
        format!("device={device}")
    }

    fn carrying(token: &str) -> String {
        format!("token={token}")
    }

    fn an_account(id: &str) -> bool {
        id.starts_with("admin")
    }

    fn answering(body: &str) -> bool {
        body == "up"
    }
}

pub(crate) fn administrator() -> Arc<Credential> {
    Arc::new(Credential {
        username: "admin".to_owned(),
        password: ('d'..='q').collect(),
    })
}

pub(crate) fn server(fake: &Arc<Fake>) -> Server<Spoken> {
    Server::new(Arc::clone(fake) as _, format!("{BASE}/"), administrator())
}

pub(crate) fn header<'r>(
    request: &'r lemonfiber_ports::http::Request,
    name: &str,
) -> Option<&'r str> {
    request
        .headers
        .iter()
        .find(|(named, _)| named == name)
        .map(|(_, value)| value.as_str())
}

impl crate::recounting::Recounted for Spoken {
    fn entries(start: usize, most: usize) -> String {
        format!("/System/ActivityLog/Entries?StartIndex={start}&Limit={most}")
    }

    fn told(activity: &crate::recounting::Activity) -> bool {
        ["Warn", "Error", "Fatal"].contains(&activity.severity.as_str())
            && activity.user.as_deref().is_none_or(str::is_empty)
            && !activity.kind.starts_with("user.")
    }
}
