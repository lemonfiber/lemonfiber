//! `status.watch`: what the monitor watching the stack from outside it is asked.
//!
//! It answers whether it answers and every monitor it holds, is told to make, update and
//! remove the monitors lemonfiber provisions, each under a tag of lemonfiber's own, and is
//! told of each check-in of a job lemonfiber runs on a beat.

use lemonfiber_ports::service::{
    Covers, Monitor, MonitorKind, Monitoring, Provision, Provisioned, Reach, ToldMonitor,
};

use super::NAMED;

/// The seconds between the check-ins the conformance cases' heartbeat expects, and the
/// seconds past them it waits.
const EVERY: u64 = 60;

/// How many check-ins in a row the conformance cases' heartbeat misses before it alarms.
const RETRIES: u32 = 1;

/// How long a watcher asked to make or update a monitor may take to answer: one that
/// reads its monitors from a file it polls answers once it has read the monitor.
pub const PROVISION_DEADLINE: std::time::Duration = std::time::Duration::from_secs(45);

/// How long a watcher told every monitor at once may take to answer: one that reads its
/// monitors from a file it polls writes them all and waits for that file to be read once.
pub const PROVISION_ALL_DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);

/// The heartbeat the conformance cases provision, check in to and retire.
fn heartbeat() -> Provision {
    Provision {
        tag: tag(),
        kind: MonitorKind::Heartbeat,
        target: NAMED.to_owned(),
        every_s: EVERY,
        grace_s: Some(EVERY),
        retries: RETRIES,
        accepted: None,
    }
}

/// The tag of the heartbeat the conformance cases provision, check in to and retire.
fn tag() -> String {
    Covers::Job(NAMED.to_owned()).tag()
}

crate::contract! {
    /// `status.watch`: the outside watcher.
    pub mod watch = "status.watch" @ 1 holds [
        crate::Held::kept("monitors", "Monitors the operator made"),
        crate::Held::kept("readings", "Every reading it took"),
    ] {
        impl Monitoring {
            /// Whether it answers, and why not where it does not.
            fn reachable() -> Reach where asks = Asked {};
            /// Every monitor it holds.
            fn monitors() -> Vec<Monitor> where secret = &["/*/target"], asks = Asked {};
            /// Make or update the one monitor holding a tag.
            fn provision(refer provision: &Provision as Provision) -> Provisioned where deadline = PROVISION_DEADLINE, asks = Asked { provision: heartbeat() };
            /// Record a check-in of the heartbeat holding a tag.
            fn check_in(str tag: &str) -> () where asks = Asked { tag: tag() };
            /// Remove the monitor holding a tag, and nothing where none does.
            fn retire(str tag: &str) -> () where asks = Asked { tag: tag() };
            /// Hold a monitor for each provision and none for each tag to retire, all at once.
            fn provision_all(slice provisions: &[Provision] as Provision, slice retire: &[String] as String) -> Vec<ToldMonitor> where since = 2, deadline = PROVISION_ALL_DEADLINE, asks = Asked {
                provisions: vec![heartbeat()],
                retire: vec![Covers::Job(format!("{NAMED}-gone")).tag()],
            };
        }
    }
}
