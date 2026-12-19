//! What a plugin's services may ask for: core capabilities, never a service by name.

use std::collections::BTreeSet;

use lemonfiber_manifest::container::{Value, MEDIA};

use crate::schema::Manifest;
use crate::{claiming, vocabulary, Violation};

/// Every ask held to its own service and to the published core vocabulary.
pub(super) fn asked(manifest: &Manifest, found: &mut Vec<Violation>) {
    let one = manifest.services.len() == 1;
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (at, ask) in manifest.asking.iter().enumerate() {
        let location = ask
            .service
            .as_deref()
            .map_or_else(|| format!("ask #{}", at + 1), |id| format!("ask {id}"));
        let named = format!("{location}.capability");
        if vocabulary::is_core_name(&ask.capability) {
            if !claiming::awaiting(&ask.capability) {
                claiming::core(&ask.capability, &named, vocabulary::removed(), found);
            }
        } else {
            found.push(Violation {
                location: named,
                message: format!(
                    "{} is not a core capability; a plugin asks only by core capability, and a \
                     namespaced one carries the id of the plugin it belongs to, so asking for it \
                     would name that plugin",
                    ask.capability
                ),
            });
        }
        let Some(service) =
            super::naming::names(manifest, ask.service.as_deref(), &location, one, found)
        else {
            continue;
        };
        if !seen.insert((service.id.as_str(), ask.capability.as_str())) {
            found.push(Violation {
                location: location.clone(),
                message: format!("{} asks for {} twice", service.id, ask.capability),
            });
        }
        if service.provides.contains(&ask.capability) {
            found.push(Violation {
                location: location.clone(),
                message: format!(
                    "{} asks for {}, which it provides itself; nothing asks itself",
                    service.id, ask.capability
                ),
            });
        }
        for api in ask
            .native
            .iter()
            .flat_map(lemonfiber_manifest::container::Apis::names)
            .filter(|api| !lemonfiber_manifest::container::is_api_name(api))
        {
            found.push(Violation {
                location: format!("{location}.native"),
                message: format!("{api} is not one lowercase word"),
            });
        }
        if let Some(media) = &ask.media_types {
            filing(media, &format!("{location}.media_types"), found);
        }
        if ask.each {
            let held = service.env.iter().filter(
                |(_, value)| matches!(value, Value::Url(url) if url.url_of == ask.capability),
            );
            found.extend(held.map(|(name, _)| Violation {
                location: format!("service {}.env.{name}", service.id),
                message: format!(
                    "asks for the address of {}, which {} asks each of; a variable holds one \
                     address",
                    ask.capability, service.id
                ),
            }));
        }
    }
    addressed(manifest, found);
}

/// The media an ask names, held to the stack manifest's vocabulary: at least one, and
/// none twice.
fn filing(media: &[String], location: &str, found: &mut Vec<Violation>) {
    if media.is_empty() {
        found.push(Violation {
            location: location.to_owned(),
            message: "names no medium; leave it out to reach every filler".to_owned(),
        });
    }
    let mut seen = BTreeSet::new();
    for medium in media {
        if !MEDIA.contains(&medium.as_str()) {
            found.push(Violation {
                location: location.to_owned(),
                message: format!("names {medium:?}, which is not one of {}", MEDIA.join(", ")),
            });
        } else if !seen.insert(medium.as_str()) {
            found.push(Violation {
                location: location.to_owned(),
                message: format!("names {medium} twice"),
            });
        }
    }
}

/// Every address a variable asks for held to the published core vocabulary, as an ask is.
fn addressed(manifest: &Manifest, found: &mut Vec<Violation>) {
    for service in &manifest.services {
        for (name, value) in &service.env {
            let Value::Url(url) = value else { continue };
            if vocabulary::is_core_name(&url.url_of) {
                claiming::core(
                    &url.url_of,
                    &format!("service {}.env.{name}", service.id),
                    vocabulary::removed(),
                    found,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
