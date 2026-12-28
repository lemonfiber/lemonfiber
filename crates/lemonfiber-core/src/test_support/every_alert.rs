//! Every kind of alert this build raises, and an alert holding a made-up name wherever one
//! can stand.

use crate::alert::{Alert, Moment, Notification};
use crate::error::{Remedy, Severity};
use crate::queue::Stall;

/// A title, a member, a device, a path and two addresses nobody has.
pub(crate) const NAMES: [&str; 6] = [
    "Zilverschip Boven Water",
    "Marguerite",
    "keukentablet",
    "/Volumes/Buitenschijf/films",
    "203.0.113.77",
    "kijk.buitenhuis.example",
];

/// Every one of [`NAMES`] in one sentence.
pub(crate) fn named() -> String {
    NAMES.join(" ")
}

/// Every kind an alert is raised as: each code there is, each way a download is stuck, and
/// each written where it is raised.
pub(crate) fn kinds() -> Vec<String> {
    use crate::health::observed::{CRASH_LOOPING, LEAKING, STOPPED, UNHEALTHY, UNVERIFIED};
    crate::error::codes::every_declared()
        .into_iter()
        .map(|declared| declared.code().as_str().to_owned())
        .chain(Stall::ALL.into_iter().map(crate::queue::run::kind_for))
        .chain(
            [
                STOPPED,
                CRASH_LOOPING,
                UNHEALTHY,
                LEAKING,
                UNVERIFIED,
                crate::app::boot::KIND,
                crate::app::member_faults::KIND,
                crate::app::forwarding::NOT_PASSED,
                crate::notify::run::CHANNEL_REFUSED,
            ]
            .map(str::to_owned),
        )
        .collect()
}

/// An alert of `kind` with every name there is in each field that can hold one.
pub(crate) fn naming(kind: &str, moment: Moment) -> Alert {
    let check = format!("{kind}.{}", named());
    Alert {
        id: Some(Alert::named(&check, 1)),
        check: check.clone(),
        kind: kind.to_owned(),
        notification: Notification::Problem,
        moment,
        severity: Severity::Error,
        summary: named(),
        meaning: named(),
        remedies: vec![Remedy::new(named()).with_detail(named())],
        affected: vec![check],
        exit: None,
    }
}
