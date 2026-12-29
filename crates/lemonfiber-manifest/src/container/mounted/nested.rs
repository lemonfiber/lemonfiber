//! A mount beneath another the service writes to, where the service starts behind the program
//! that holds it back until its network is closed: what it writes there could lead the inner
//! one over that program the next time it starts.

use super::super::{lies_inside, Container, DATA, EGRESS_GUARD};

impl Container<'_> {
    /// Each path something is mounted at beneath one the service can write to, where it can
    /// run inside another's network.
    pub(super) fn nested(&self, found: &mut Vec<(String, String)>) {
        if !self.waits_behind() {
            return;
        }
        let outer: Vec<&str> = self.written().collect();
        for (field, inner) in self.landings() {
            if let Some(outer) = outer.iter().find(|outer| lies_inside(inner, outer)) {
                found.push((
                    self.at(&field),
                    format!(
                        "{inner} lies inside {outer}, which it can write to, and what it writes \
                         there could take the place of the program that holds it back until its \
                         network is closed"
                    ),
                ));
            }
        }
    }

    /// Whether it can run inside another service's network: a guard's, or that of a fence it
    /// declares or is given for being confined and published.
    fn waits_behind(&self) -> bool {
        let declared = self.network.is_some_and(|network| {
            network.via.is_some() || network.fenced || network.internal || network.fronted
        });
        let hosting = self.provides.iter().any(|one| one == EGRESS_GUARD);
        declared || (!self.posture.is_standard() && (self.port.is_some() || hosting))
    }

    /// Each path it can write to that outlasts its container.
    fn written(&self) -> impl Iterator<Item = &str> {
        (!self.config_ro)
            .then(|| self.configuration())
            .into_iter()
            .chain((self.takes_data && !self.data_ro).then_some(DATA))
            .chain(
                self.mounts
                    .iter()
                    .filter(|mount| !mount.ro)
                    .map(|mount| mount.to.as_str()),
            )
            .chain(self.shares_config)
            .chain(self.rehearsal.map(|rehearsal| rehearsal.at.as_str()))
    }

    /// Each path something is mounted at, with the field naming it.
    fn landings(&self) -> impl Iterator<Item = (String, &str)> {
        std::iter::once(("config_path".to_owned(), self.configuration()))
            .chain(
                self.mounts
                    .iter()
                    .map(|mount| (format!("mount {}", mount.to), mount.to.as_str())),
            )
            .chain(self.pictures.map(|path| ("pictures".to_owned(), path)))
            .chain(
                self.tmpfs
                    .iter()
                    .map(|path| (format!("tmpfs {path}"), path.as_str())),
            )
            .chain(
                self.shares_config
                    .map(|path| ("shares_config".to_owned(), path)),
            )
            .chain(
                self.rehearsal
                    .map(|rehearsal| ("rehearsal".to_owned(), rehearsal.at.as_str())),
            )
    }
}
