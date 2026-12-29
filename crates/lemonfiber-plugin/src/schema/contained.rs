//! A plugin service's container fields, as the one model every service's are.

use lemonfiber_manifest::container::{Container, Reached, Secret};

use super::{Bind, Health, Service};

impl Service {
    /// Its container fields, as the one model every service's are, its settings in
    /// `plugin`'s namespace and `secrets` the ones its manifest declares.
    #[must_use]
    pub fn container<'a>(&'a self, plugin: &'a str, secrets: &'a [Secret]) -> Container<'a> {
        Container {
            id: &self.id,
            namespace: plugin,
            port: self.port,
            listens: self.listens,
            publish: &self.publish,
            takes_data: self.takes_data,
            data_ro: self.data_ro,
            config_path: self.config_path.as_deref(),
            config_ro: self.config_ro,
            mounts: &self.mount,
            pictures: self.pictures.as_deref(),
            shares_config: self.shares_config.as_deref(),
            rehearsal: self.rehearsal.as_ref(),
            rebuilt: &self.rebuilt,
            fronts: self.fronts.as_deref(),
            tmpfs: &self.tmpfs,
            env: &self.env,
            secrets,
            user_mode: self.user_mode.as_ref(),
            posture: self.posture,
            mem_limit_mib: self.mem_limit_mib,
            network: self.network.as_ref(),
            egress: self.egress.as_ref(),
            shape: self.shape,
            hostname: self.container_hostname.as_deref(),
            certificate: self.certificate.as_ref(),
            provides: &self.provides,
            reached: Reached {
                speaks: !self.speaks.is_empty(),
                binds: self.bind.is_some(),
                loopback: self.bind == Some(Bind::Loopback),
            },
            args: self.args.as_deref(),
            health: self.health.as_ref().map(Health::checking),
            schedule: self.schedule.as_ref(),
            metrics: self.metrics.as_ref(),
            own: self.own.as_ref(),
            grants: &self.grants,
            depends_on: &self.depends_on,
        }
    }
}
