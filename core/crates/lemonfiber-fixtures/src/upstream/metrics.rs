//! The upstream as a metrics renderer.

use async_trait::async_trait;
use lemonfiber_ports::service::{Dashboard, Failure, Handed, Panel, Provisioning, Rendering};

use super::Upstream;

#[async_trait]
impl Rendering for Upstream {
    async fn dashboards(&self) -> Result<Vec<Dashboard>, Failure> {
        self.tell("dashboards".to_owned());
        Ok(vec![Dashboard {
            name: "saved".to_owned(),
            title: "Saved by the operator".to_owned(),
            panels: vec![Panel {
                title: "Queue".to_owned(),
                query: "sonarr_queue_total".to_owned(),
            }],
        }])
    }
    async fn provision(&self, provisioning: &Provisioning) -> Result<Handed, Failure> {
        self.tell(format!("provision {provisioning:?}"));
        Ok(handed(provisioning))
    }
}

/// What provisioning comes to: a change where it is rehearsed, taken up on a restart where not.
fn handed(provisioning: &Provisioning) -> Handed {
    if provisioning.dry_run {
        Handed::Changed
    } else {
        Handed::OnRestart
    }
}
