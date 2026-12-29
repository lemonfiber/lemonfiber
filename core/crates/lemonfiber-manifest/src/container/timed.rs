//! A run-and-exit service: one that runs to completion at the times its setting names,
//! and that nothing reaches while it is not running.

use crate::schedule::{Cron, Schedule};

use super::{Container, NAMESPACED};

/// The field a service declares it in.
pub(super) const FIELD: &str = "schedule";

/// Each way `schedule` names no time, a setting outside the namespace of `container`,
/// or is declared by a service something reaches, as the part of the field it names and
/// what.
pub(super) fn untimed(
    container: &Container<'_>,
    schedule: &Schedule,
) -> Vec<(&'static str, String)> {
    let (id, namespace) = (container.id, container.namespace);
    let reached = [
        (container.reached.speaks, "speaks a contract"),
        (
            container.port.is_some() || !container.publish.is_empty(),
            "publishes a port",
        ),
        (container.reached.binds, "declares bind"),
        (
            !container.provides.is_empty(),
            "provides a capability an ask is filled by",
        ),
    ];
    let default = Cron::parse(&schedule.default).is_none().then(|| {
        (
            ".default",
            format!(
                "{} is no time {id} runs at: a five-field cron expression or one of @hourly, \
                 @daily, @weekly and @monthly",
                schedule.default
            ),
        )
    });
    let setting = (!container.namespaced(&schedule.setting)).then(|| {
        (
            ".setting",
            format!(
                "{} is not a setting of {namespace}'s, written {namespace}{NAMESPACED}<name>, so \
                 the times {id} runs at would be read from a setting something else holds",
                schedule.setting
            ),
        )
    });
    let reaching = reached
        .into_iter()
        .filter(|(holds, _)| *holds)
        .map(|(_, why)| {
            (
                "",
                format!(
                    "{id} {why}, and a service that runs only at the times its schedule names is \
                 not there to be reached the rest of the time"
                ),
            )
        });
    default.into_iter().chain(setting).chain(reaching).collect()
}
