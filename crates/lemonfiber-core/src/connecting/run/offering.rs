//! The offer to connect a server: what it goes by, and what is said of who keeps guessing there.

use super::folders;
use crate::app::targets::connected::Connected;
use crate::ports::service::Guessing;

/// The name of the offer to connect as `record` says, of a server that does `guessing` with
/// wrong passwords: the mark, and a digest over everything the operator read.
pub(super) fn offer(record: &Connected, guessing: Guessing) -> String {
    let certificate = record.line.certificate_sha256.as_deref();
    crate::agreement::joined(&[
        record.mark.clone(),
        crate::agreement::sealed(&[
            &record.mark,
            &record.service,
            &record.server.id,
            &record.server.name,
            &record.server.version,
            &record.address,
            record.household.as_deref().unwrap_or_default(),
            certificate.unwrap_or_default(),
            guessing_said(guessing),
            folders::READS[0],
            folders::READS[1],
            record
                .starting_over
                .as_ref()
                .map_or("", |over| over.service.as_str()),
        ]),
    ])
}

/// What is said of a release that does `guessing` with somebody who keeps trying passwords.
#[must_use]
pub(super) const fn guessing_said(guessing: Guessing) -> &'static str {
    match guessing {
        Guessing::LocksNone => {
            "This version doesn't stop somebody who keeps guessing passwords. Use long passwords \
             there."
        }
        Guessing::LocksWhereSet => {
            "This version only stops somebody who keeps guessing passwords for people it was \
             switched on for. Use long passwords there."
        }
        Guessing::NotKnown => {
            "It isn't known whether this version stops somebody who keeps guessing passwords. \
             Use long passwords there."
        }
    }
}
