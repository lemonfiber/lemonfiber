//! Which media servers a request service may say it signs a household in through.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_manifest::ApiKind;

use crate::schema::Service;
use crate::Violation;

/// The media servers a request service may name, each by the name its `native` declares.
pub const MEDIA_SERVERS: [&str; 3] = [ApiKind::Jellyfin.name(), "emby", "plex"];

/// Whether a service naming the media servers it signs a household in through provides
/// `request.intake`, and names at least one, each once and each one lemonfiber knows.
pub(super) fn named(service: &Service, found: &mut Vec<Violation>) {
    let Some(through) = service.signs_in_through.as_deref() else {
        return;
    };
    let mut refused = |message: String| {
        found.push(Violation {
            location: format!("service {}.signs_in_through", service.id),
            message,
        });
    };
    if !service
        .provides
        .iter()
        .any(|provided| provided == intake::CAPABILITY)
    {
        refused(format!(
            "names the media servers this service signs a household in through, which only a \
             service that provides {} may name",
            intake::CAPABILITY
        ));
    }
    if through.is_empty() {
        refused(
            "names no media server: name each it signs a household in through, or leave it out"
                .to_owned(),
        );
    }
    let mut seen = BTreeSet::new();
    for named in through {
        if !MEDIA_SERVERS.contains(&named.as_str()) {
            refused(format!(
                "names {named}, which is not a media server lemonfiber knows: {}",
                MEDIA_SERVERS.join(", ")
            ));
        } else if !seen.insert(named) {
            refused(format!("names {named} twice"));
        }
    }
}

#[cfg(test)]
mod tests;
