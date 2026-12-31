//! Where a container's paths land: its configuration directory, its mounts, its
//! temporary filesystems and the configuration it shares, each a target of its own.

use super::{beneath, holds_pictures, is_source, lies_inside, shares_a_source, target, Container};

impl Container<'_> {
    pub(super) fn placed(&self, found: &mut Vec<(String, String)>) {
        if let Some(path) = self.config_path {
            if let Some(wrong) = target(path, true) {
                found.push((self.at("config_path"), format!("{path} {wrong}")));
            }
        }
    }

    pub(super) fn mounted(&self, found: &mut Vec<(String, String)>) {
        let mut targets = vec![self.configuration()];
        for (index, mount) in self.mounts.iter().enumerate() {
            let at = self.at(&format!("mount {}", mount.to));
            if shares_a_source(self.mounts, index) {
                found.push((
                    at.clone(),
                    format!("{} is the source of another of its mounts", mount.from),
                ));
            }
            if !is_source(&mount.from) {
                found.push((
                    at.clone(),
                    format!(
                        "{} is not a relative path inside its own mount tree",
                        mount.from
                    ),
                ));
            }
            self.landed(at.clone(), &mount.to, &mut targets, found);
            if self.pictures.is_some() && holds_pictures(&mount.from) {
                found.push((
                    at.clone(),
                    format!("{} is where lemonfiber keeps its pictures", mount.from),
                ));
            }
            if let Some(outer) = self
                .mounts
                .iter()
                .find(|other| lies_inside(&mount.from, &other.from))
            {
                found.push((
                    at,
                    format!(
                        "{} lies inside {}, another of its sources",
                        mount.from, outer.from
                    ),
                ));
            }
        }
        if let Some(path) = self.pictures {
            self.landed(self.at("pictures"), path, &mut targets, found);
        }
        for path in self.tmpfs {
            self.landed(self.at(&format!("tmpfs {path}")), path, &mut targets, found);
        }
        if let Some(path) = self.shares_config {
            let at = self.at("shares_config");
            if self.fronts.is_none() {
                found.push((
                    at.clone(),
                    "shares the configuration of the service it fronts, and fronts none".to_owned(),
                ));
            }
            self.landed(at, path, &mut targets, found);
        }
        if let Some(rehearsal) = self.rehearsal {
            let at = self.at("rehearsal");
            if self.shares_config.is_none() {
                found.push((
                    at.clone(),
                    "configures a rehearsal beside the configuration it shares, and shares none"
                        .to_owned(),
                ));
            }
            self.landed(at, &rehearsal.at, &mut targets, found);
        }
        if self.data_ro && !self.takes_data {
            found.push((
                self.at("data_ro"),
                "takes the data mount read-only, and takes no data mount".to_owned(),
            ));
        }
        if let Some(certificate) = self.certificate {
            found.extend(
                certificate
                    .broken(self.provides)
                    .into_iter()
                    .map(|wrong| (self.at("certificate"), wrong)),
            );
        }
        for path in self.rebuilt {
            if let Some(wrong) = self.unrebuilt(path) {
                found.push((
                    self.at(&format!("rebuilt {path}")),
                    format!("{path} {wrong}"),
                ));
            }
        }
    }

    /// Why `path` cannot be one the service rebuilds, where it cannot: a backup leaves out what
    /// is named there and a restore takes it away, so it lies where lemonfiber made a place for
    /// this service alone, which the service writes.
    fn unrebuilt(&self, path: &str) -> Option<&'static str> {
        if !is_source(path) {
            return Some(
                "is not a relative path beneath its configuration directory or a mount of its own",
            );
        }
        let mount = beneath(self.mounts, path)?;
        if target(&mount.to, self.takes_data).is_some() {
            return Some("lies beneath a mount that is not its own to rebuild");
        }
        mount
            .ro
            .then_some("lies beneath a mount it only reads, so somebody else brought what is there")
    }

    fn landed<'a>(
        &self,
        at: String,
        to: &'a str,
        targets: &mut Vec<&'a str>,
        found: &mut Vec<(String, String)>,
    ) {
        if let Some(wrong) = target(to, self.takes_data) {
            found.push((at.clone(), format!("{to} {wrong}")));
        }
        if targets.contains(&to) {
            found.push((at, format!("{to} is the target of another mount")));
        }
        targets.push(to);
    }
}
