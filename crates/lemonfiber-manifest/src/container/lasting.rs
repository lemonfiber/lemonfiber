//! Where an egress guard's image reads the firewall commands it runs after its own rules: a
//! file of its own container, which nothing else of the service lands on.

use super::{lies_inside, target, Container, Shape, DATA, WAITING_IN};

/// The field naming that file.
const FIELD: &str = "last_rules";

impl Container<'_> {
    /// Each way the file it names is not one lemonfiber alone can write there.
    pub(super) fn lasting(&self, found: &mut Vec<(String, String)>) {
        let Some(path) = self.last_rules else {
            return;
        };
        let at = self.at(FIELD);
        if self.shape != Some(Shape::EgressGuard) {
            found.push((
                at.clone(),
                format!(
                    "is only for a service whose shape is {}",
                    Shape::EgressGuard.name()
                ),
            ));
        }
        if let Some(wrong) = target(path, false) {
            found.push((at, format!("{path} {wrong}")));
            return;
        }
        let over = self
            .landing()
            .find(|other| path == *other || lies_inside(path, other) || lies_inside(other, path));
        if let Some(other) = over {
            found.push((
                at,
                format!("{path} shares a path with {other}, which lemonfiber mounts there"),
            ));
        }
    }

    /// Every path lemonfiber mounts something at in the service, and those it keeps to itself.
    fn landing(&self) -> impl Iterator<Item = &str> {
        [DATA, WAITING_IN, self.configuration()]
            .into_iter()
            .chain(self.mounts.iter().map(|mount| mount.to.as_str()))
            .chain(self.tmpfs.iter().map(String::as_str))
            .chain(self.pictures)
            .chain(self.shares_config)
            .chain(self.rehearsal.map(|rehearsal| rehearsal.at.as_str()))
    }
}
