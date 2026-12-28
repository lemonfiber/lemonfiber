//! `status.watch` across its contract: one script run against a watcher in process and
//! through the contract, which must answer alike and be told alike.

use lemonfiber_ports::service::{Covers, Failure, MonitorKind, Monitoring, Provision};

use super::{crosses_alike, watch};
use crate::capabilities::status;

/// A result as the script writes it down: a failure by its kind and words alone, since the
/// service it names is the one asked rather than the one that answered.
fn said<T: std::fmt::Debug>(result: Result<T, Failure>) -> String {
    match result {
        Ok(answer) => format!("{answer:?}"),
        Err(Failure::Refused { detail, .. }) => format!("refused: {detail}"),
        Err(Failure::Disallowed { detail, .. }) => format!("disallowed: {detail}"),
        Err(failure) => format!("{failure}"),
    }
}

/// Every operation of the capability, each answer written down.
async fn script<M: Monitoring>(watcher: &M) -> Vec<String> {
    let provision = |kind| Provision {
        tag: Covers::EntryPoint("jellyfin".to_owned()).tag(),
        kind,
        target: "https://watch.house.lan".to_owned(),
        every_s: 60,
        grace_s: Some(30),
        retries: 3,
        accepted: None,
    };
    vec![
        said(watcher.reachable().await),
        said(watcher.monitors().await),
        said(watcher.provision(&provision(MonitorKind::Http)).await),
        said(watcher.provision(&provision(MonitorKind::Keyword)).await),
        said(watcher.check_in("lemonfiber:job:guard").await),
        said(watcher.check_in("lemonfiber:service:sonarr").await),
        said(watcher.retire("lemonfiber:service:sonarr").await),
        said(watcher.retire("router").await),
        said(
            watcher
                .provision_all(
                    &[
                        provision(MonitorKind::Http),
                        provision(MonitorKind::Keyword),
                    ],
                    &[
                        "lemonfiber:job:guard",
                        "lemonfiber:service:sonarr",
                        "router",
                    ]
                    .map(str::to_owned),
                )
                .await,
        ),
    ]
}

#[tokio::test]
async fn a_watcher_answers_and_is_told_through_its_contract_as_it_is_in_process() {
    crosses_alike!(
        script,
        watch::Adapter,
        [
            "reachable",
            "monitors",
            "provision",
            "provision",
            "check_in",
            "check_in",
            "retire",
            "retire",
            "provision_all"
        ]
    );
}

#[test]
fn a_provision_waits_for_the_watcher_to_read_the_monitor_and_all_of_them_for_one_read() {
    let declared = watch::capability()
        .operations
        .iter()
        .map(|operation| (operation.name, operation.bounds.deadline))
        .filter(|(_, deadline)| *deadline != crate::client::DEADLINE)
        .collect::<Vec<_>>();
    assert_eq!(
        declared,
        [
            ("provision", status::PROVISION_DEADLINE),
            ("provision_all", status::PROVISION_ALL_DEADLINE)
        ]
    );
    assert!(status::PROVISION_ALL_DEADLINE > status::PROVISION_DEADLINE);
    assert_eq!(
        status::PROVISION_DEADLINE,
        std::time::Duration::from_secs(45)
    );
}
