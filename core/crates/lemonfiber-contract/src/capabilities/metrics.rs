//! `metrics.render`: what the metrics renderer is asked.
//!
//! It answers every dashboard it holds with its panels' queries, and is provisioned with
//! every dashboard the core generates and the datasource it reads the core's store through.

use lemonfiber_ports::service::{Dashboard, Datasource, Handed, Panel, Provisioning, Rendering};

use super::{TOLD_PINNED, TOLD_WITH};

/// Where the conformance cases point a renderer's datasource: an address nothing answers at.
const QUERIED_AT: &str = "https://core.conformance.invalid/api/metrics/query";

/// The dashboard the conformance cases provision.
fn generated() -> Dashboard {
    Dashboard {
        name: "stack".to_owned(),
        title: "Stack".to_owned(),
        panels: vec![Panel {
            title: "up".to_owned(),
            query: "up".to_owned(),
        }],
    }
}

crate::contract! {
    /// `metrics.render`: the metrics renderer.
    pub mod render = "metrics.render" @ 1 holds [
        crate::Held::kept("dashboards", "Dashboards the operator saved in it"),
    ] {
        impl Rendering {
            /// Every dashboard it holds, with its panels' queries.
            fn dashboards() -> Vec<Dashboard> where asks = Asked {};
            /// Hold the generated dashboards read-only and read the store through the datasource.
            fn provision(refer provisioning: &Provisioning as Provisioning) -> Handed where asks = Asked {
                provisioning: Provisioning {
                    dashboards: vec![generated()],
                    datasource: Datasource {
                        address: QUERIED_AT.to_owned(),
                        key: TOLD_WITH.to_owned(),
                        pin: TOLD_PINNED.to_owned(),
                    },
                    dry_run: true,
                },
            };
        }
    }
}
