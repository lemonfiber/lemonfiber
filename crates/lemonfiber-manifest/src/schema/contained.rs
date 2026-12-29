//! A stack service's container fields, as the one model every service's are.

use crate::container::{Container, Reached};
use crate::Service;

impl Service {
    /// Its container fields, its settings in its own id's namespace.
    #[must_use]
    pub fn container(&self) -> Container<'_> {
        Container {
            id: &self.id,
            namespace: &self.id,
            port: self.port,
            listens: self.listens,
            publish: &self.publish,
            takes_data: self.takes_data,
            data_ro: self.data_ro,
            config_path: self.config_path.as_deref(),
            config_ro: self.config_ro,
            mounts: &self.mount,
            pictures: None,
            shares_config: self.shares_config.as_deref(),
            rehearsal: self.rehearsal.as_ref(),
            rebuilt: &self.rebuilt,
            fronts: None,
            tmpfs: &self.tmpfs,
            env: &self.env,
            secrets: &self.secret,
            user_mode: self.user_mode.as_ref(),
            posture: self.posture,
            mem_limit_mib: self.mem_limit_mib,
            network: self.network.as_ref(),
            egress: self.egress.as_ref(),
            shape: self.shape,
            last_rules: self.last_rules.as_deref(),
            certificate: self.certificate.as_ref(),
            hostname: self.container_hostname.as_deref(),
            provides: &self.provides,
            reached: Reached {
                speaks: false,
                binds: self.bind.is_some(),
                loopback: self.port.is_some() && self.bind != Some(crate::Bind::Lan),
            },
            args: self.args.as_deref(),
            health: self.health.as_ref().map(crate::Health::checking),
            schedule: self.schedule.as_ref(),
            metrics: self.metrics.as_ref(),
            grants: &self.grants,
            depends_on: &self.depends_on,
        }
    }
}
