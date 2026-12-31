//! What the request a secret declares as `tried` is held to: whose secret it is, where it is
//! asked, what it presents and what its answers say.

use lemonfiber_manifest::container::egressed::is_host;
use lemonfiber_manifest::container::trying::{Presented, Request, Tried};
use lemonfiber_manifest::container::within::PLACE;
use lemonfiber_manifest::container::Value;
use url::Url;

use crate::schema::{Manifest, Secret, Service};
use crate::Violation;

/// Every status an answer may be listed under.
const STATUSES: std::ops::RangeInclusive<u16> = 200..=599;

/// The statuses that send the asker elsewhere.
const REDIRECTS: std::ops::RangeInclusive<u16> = 300..=399;

/// What each secret declaring `tried` breaks.
pub(super) fn declared(manifest: &Manifest, found: &mut Vec<Violation>) {
    for secret in &manifest.secrets {
        let Some(tried) = &secret.tried else {
            continue;
        };
        let service = manifest
            .services
            .iter()
            .find(|service| service.id == secret.of);
        let mut broken = entered(secret, service);
        match tried {
            Tried::Asked(request) => broken.extend(asked(manifest, secret, service, request)),
            Tried::With(part) => broken.extend(together(manifest, secret, &part.with)),
        }
        found.extend(broken.into_iter().map(|message| Violation {
            location: format!("secret {}.tried", secret.id),
            message,
        }));
    }
}

/// What keeps `secret`, of `service` where it is one of the plugin's own, from being one the
/// operator enters for it and that can be tried before that service needs it.
fn entered(secret: &Secret, service: Option<&Service>) -> Vec<String> {
    let mut broken = Vec::new();
    if secret.minted.is() {
        broken.push("tries a secret lemonfiber mints, which nobody enters".to_owned());
    }
    if secret.lapses_s.is_some() {
        broken.push(
            "tries a code that lapses, which the claim it is entered for takes once".to_owned(),
        );
    }
    let Some(service) = service.filter(|_| secret.serves.is_none()) else {
        broken.push(format!(
            "tries a credential that crosses from {}, which holds it already",
            secret.of
        ));
        return broken;
    };
    if !reads(service, &secret.id) {
        broken.push(format!(
            "tries a secret {} does not read, in its env or its upstream",
            service.id
        ));
    }
    if service.egress.is_some() && secret.needed_to_start() {
        broken.push(format!(
            "tries a secret {} needs to start through its egress, which runs only beside a \
             service that has started",
            service.id
        ));
    }
    broken
}

/// Whether `service` is handed the secret `id`, in its environment or its `upstream`.
fn reads(service: &Service, id: &str) -> bool {
    service
        .env
        .values()
        .filter_map(|value| match value {
            Value::Secret(of) => Some(of),
            _ => None,
        })
        .chain(service.upstream.values())
        .any(|of| of.secret == id)
}

/// What `request`, declared by `secret`, breaks.
fn asked(
    manifest: &Manifest,
    secret: &Secret,
    service: Option<&Service>,
    request: &Request,
) -> Vec<String> {
    let mut broken = Vec::new();
    match host(&request.url) {
        Ok(host) => broken.extend(service.into_iter().flat_map(|one| reached(one, &host))),
        Err(message) => broken.push(message),
    }
    for named in request.secrets() {
        if let Err(message) = same_service(manifest, secret, named) {
            broken.push(message);
        }
    }
    if !request.secrets().contains(secret.id.as_str()) {
        broken.push("presents the secret itself nowhere, in no header and not in json".to_owned());
    }
    broken.extend(request.presented().filter_map(misplaced));
    broken.extend(
        request
            .headers
            .keys()
            .filter(|name| !is_header(name))
            .map(|name| format!("sends {name:?}, which is no header name")),
    );
    broken.extend(answers(request));
    broken
}

/// The host `url` is asked at.
///
/// # Errors
///
/// Why it is not one `https` address at a DNS name, written as it is asked, with neither a
/// user, a query nor a fragment.
fn host(url: &str) -> Result<String, String> {
    let refused = |why: &str| Err(format!("asks {url:?}, which {why}"));
    let Ok(read) = Url::parse(url) else {
        return refused("is no address");
    };
    if read.scheme() != "https" {
        return refused("is not https");
    }
    if !read.username().is_empty() || read.password().is_some() {
        return refused("holds a user");
    }
    if read.query().is_some() {
        return refused("holds a query");
    }
    if read.fragment().is_some() {
        return refused("holds a fragment");
    }
    let Some(host) = read.host_str().filter(|host| is_host(host)) else {
        return refused("is not at a DNS name");
    };
    if read.as_str() != url && read.as_str().strip_suffix('/') != Some(url) {
        return refused(&format!("is asked as {}: write it so", read.as_str()));
    }
    Ok(host.to_owned())
}

/// What keeps `service` from reaching `host`: `reaches` that does not name it, and `egress`
/// that does not carry it there.
fn reached(service: &Service, host: &str) -> Vec<String> {
    let mut broken = Vec::new();
    if !service
        .reaches
        .as_deref()
        .is_some_and(|said| names(said, host))
    {
        broken.push(format!(
            "asks {host}, which the reaches of {} does not name",
            service.id
        ));
    }
    if service
        .egress
        .as_ref()
        .is_some_and(|egress| !egress.every_host().contains(host))
    {
        broken.push(format!(
            "asks {host}, which the egress of {} does not carry it to",
            service.id
        ));
    }
    broken
}

/// Whether the sentence `said` names `host`, whole and not as part of another name.
fn names(said: &str, host: &str) -> bool {
    said.split(|letter: char| !(letter.is_alphanumeric() || letter == '-' || letter == '.'))
        .any(|word| word.trim_matches('.').eq_ignore_ascii_case(host))
}

/// The secret `named` of `manifest`, where it is one of the service `secret` is of.
///
/// # Errors
///
/// Why it is not.
fn same_service<'a>(
    manifest: &'a Manifest,
    secret: &Secret,
    named: &str,
) -> Result<&'a Secret, String> {
    let Some(other) = manifest.secrets.iter().find(|one| one.id == named) else {
        return Err(format!(
            "names the secret {named}, which no [[secret]] of this manifest declares"
        ));
    };
    if other.of == secret.of {
        Ok(other)
    } else {
        Err(format!(
            "names the secret {named}, which is {}'s and not {}'s",
            other.of, secret.of
        ))
    }
}

/// What is wrong with how `value` is written: a text holding a line break, or a secret within
/// one that does not hold its place once.
fn misplaced(value: &Presented) -> Option<String> {
    let text = match value {
        Presented::Text(text) => text,
        Presented::Secret(of) => of.within.as_ref()?,
    };
    if text.chars().any(char::is_control) {
        return Some(format!(
            "presents {text:?}, which holds a control character"
        ));
    }
    let places = text.matches(PLACE).count();
    match value {
        Presented::Secret(_) if places != 1 => Some(format!(
            "presents a secret within {text:?}, which does not hold {PLACE} once"
        )),
        _ => None,
    }
}

/// Whether `name` is a header's name: letters, digits and hyphens.
fn is_header(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// What the statuses `request` lists break.
fn answers(request: &Request) -> Vec<String> {
    let lists = [("taken", &request.taken), ("refused", &request.refused)];
    let mut broken: Vec<String> = lists
        .iter()
        .filter(|(_, statuses)| statuses.is_empty())
        .map(|(list, _)| format!("lists no status as {list}"))
        .collect();
    broken.extend(
        request
            .taken
            .iter()
            .filter(|status| request.refused.contains(status))
            .map(|status| format!("lists {status} both as taken and as refused")),
    );
    for (list, statuses) in lists {
        for status in statuses {
            if REDIRECTS.contains(status) {
                broken.push(format!(
                    "lists {status} as {list}, a redirect, which is not followed"
                ));
            } else if !STATUSES.contains(status) {
                broken.push(format!(
                    "lists {status} as {list}, outside {} to {}",
                    STATUSES.start(),
                    STATUSES.end()
                ));
            }
        }
    }
    broken
}

/// What keeps `secret` from being tried by the request of the secret `with`: one that is not
/// another of the same service, that declares no request itself, or whose request leaves
/// `secret` out.
fn together(manifest: &Manifest, secret: &Secret, with: &str) -> Vec<String> {
    if with == secret.id {
        return vec!["is tried with itself".to_owned()];
    }
    let other = match same_service(manifest, secret, with) {
        Ok(other) => other,
        Err(message) => return vec![message],
    };
    match &other.tried {
        Some(Tried::Asked(request)) if request.secrets().contains(secret.id.as_str()) => Vec::new(),
        Some(Tried::Asked(_)) => vec![format!(
            "is tried with {with}, whose request does not present {}",
            secret.id
        )],
        Some(Tried::With(_)) | None => {
            vec![format!("is tried with {with}, which declares no request")]
        }
    }
}

#[cfg(test)]
mod tests;
