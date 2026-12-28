//! What a service may ask of data that is already there: a version it takes itself, and an
//! answer of its own that says one.

use lemonfiber_manifest::version::{against, Standing};

use crate::schema::Service;
use crate::Violation;

/// A version nothing was released as, which every version is ordered against.
const UNRELEASED: &str = "0";

/// Every fault in what `service` asks of data that is already there: a version later than
/// the one it runs or not ordered against it, and an answer asked for anywhere but on its
/// own port.
pub(super) fn dated(service: &Service, found: &mut Vec<Violation>) {
    let Some(data) = &service.data else {
        return;
    };
    let at = format!("service {}.data", service.id);
    let mut refuse = |field: &str, message: String| {
        found.push(Violation {
            location: format!("{at}.{field}"),
            message,
        });
    };
    let ordered = match against(&data.from, UNRELEASED) {
        Standing::Untellable => Standing::Untellable,
        _ => against(&data.from, &service.tag),
    };
    match ordered {
        Standing::Same | Standing::Earlier => {}
        Standing::Later => refuse(
            "from",
            format!(
                "is {}, which is later than the {} it runs, so it would refuse its own data",
                data.from, service.tag
            ),
        ),
        Standing::Untellable => refuse(
            "from",
            format!(
                "is {:?}, which cannot be ordered against the tag {:?} it runs, so nothing could \
                 be told to be older",
                data.from, service.tag
            ),
        ),
    }
    let Some(asked) = &data.asked else {
        return;
    };
    if !lies_on_its_own_port(&asked.path) {
        refuse(
            "asked.path",
            format!(
                "is {:?}, and only a plain path on the service's own port is asked",
                asked.path
            ),
        );
    }
    if asked.field.trim().is_empty() {
        refuse(
            "asked.field",
            "is blank, so nothing in the answer would say the version".to_owned(),
        );
    }
    if service.listens.or(service.port).is_none() {
        refuse(
            "asked",
            "asks a service that says no port it answers on".to_owned(),
        );
    }
}

/// Whether `path` is a path from the root of whoever is asked, and names no other host.
fn lies_on_its_own_port(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains(|one: char| one.is_whitespace() || one.is_control() || one == '\\')
}

#[cfg(test)]
mod tests;
