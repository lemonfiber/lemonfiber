//! A guard of the media server's streams, held to naming the file it keeps what it enforces in
//! as one it rebuilds: a backup then leaves that out and a restore takes it away, so the guard
//! lets nobody in until it is handed what it enforces now rather than going on with an old
//! list.

use lemonfiber_contract::capabilities::stream::guard;

use crate::schema::Service;
use crate::Violation;

/// The minor from which a guard is told of keys it keeps out.
const TOLD_OF_KEYS: u32 = 1;

/// Whether `service`, where it is a guard told of keys, names anything it rebuilds.
pub(super) fn named(service: &Service, found: &mut Vec<Violation>) {
    let told =
        lemonfiber_contract::declared_minor(&service.speaks, guard::CAPABILITY, guard::MAJOR)
            .is_some_and(|minor| minor >= TOLD_OF_KEYS);
    if told && service.rebuilt.is_empty() {
        found.push(Violation {
            location: format!("service {}.rebuilt", service.id),
            message: format!(
                "is missing on a service that speaks {}, so a restore would bring back what it \
                 enforced when the backup was taken; name the file it keeps that in",
                lemonfiber_contract::spoken_at(guard::CAPABILITY, guard::MAJOR, TOLD_OF_KEYS)
            ),
        });
    }
}

#[cfg(test)]
mod tests;
