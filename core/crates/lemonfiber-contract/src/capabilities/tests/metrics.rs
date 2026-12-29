//! `metrics.render` across its contract: one script run against a renderer in process and
//! through the contract, which must answer alike and be told alike.

use lemonfiber_ports::service::{Dashboard, Datasource, Failure, Panel, Provisioning, Rendering};

use super::{crosses_alike, render};

/// A result as the script writes it down.
fn said<T: std::fmt::Debug>(result: Result<T, Failure>) -> String {
    match result {
        Ok(answer) => format!("{answer:?}"),
        Err(failure) => format!("{failure}"),
    }
}

/// Every operation of the capability, each answer written down.
async fn script<R: Rendering>(renderer: &R) -> Vec<String> {
    let provisioning = |dry_run| Provisioning {
        dashboards: vec![Dashboard {
            name: "sonarr".to_owned(),
            title: "Sonarr".to_owned(),
            panels: vec![Panel {
                title: "sonarr_queue_total".to_owned(),
                query: "rate(sonarr_queue_total[5m])".to_owned(),
            }],
        }],
        datasource: Datasource {
            address: "https://host.docker.internal:8443/api/metrics/query".to_owned(),
            key: "minted".to_owned(),
            pin: "ab".repeat(32),
        },
        dry_run,
    };
    vec![
        said(renderer.dashboards().await),
        said(renderer.provision(&provisioning(true)).await),
        said(renderer.provision(&provisioning(false)).await),
    ]
}

#[tokio::test]
async fn a_renderer_answers_and_is_provisioned_through_its_contract_as_it_is_in_process() {
    crosses_alike!(
        script,
        render::Adapter,
        ["dashboards", "provision", "provision"]
    );
}

#[test]
fn a_datasource_written_for_debugging_withholds_its_key() {
    let datasource = Datasource {
        address: "https://host.docker.internal:8443/api/metrics/query".to_owned(),
        key: "minted".to_owned(),
        pin: "ab".to_owned(),
    };
    assert!(!format!("{datasource:?}").contains("minted"));
}
