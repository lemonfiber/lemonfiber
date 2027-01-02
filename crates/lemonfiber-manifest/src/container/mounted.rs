//! Where a container's paths land: its configuration directory, its mounts, its
//! temporary filesystems and the configuration it shares, each a target of its own.

use serde::{Deserialize, Serialize};

use super::{Container, holds_pictures, is_source, lies_inside, shares_a_source, target};

/// A further path mounted from the service's own mount tree.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceMount")]
pub struct Mount {
    /// The relative path inside the mount tree.
    pub from: String,
    /// The absolute path inside the container.
    pub to: String,
    /// Whether it is mounted read-only.
    #[serde(default)]
    pub ro: bool,
    /// Whether what people put into the service lies there, rather than the service's own
    /// state: no undo, update that fails, or removal of the plugin takes or replaces it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spared: bool,
    /// What the service keeps there that only makes sense together with its version, in one line
    /// for people: it goes back with the version on an undo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The file in it the service finds the others by, by its path in it: without that file it
    /// does not list what is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<String>,
}

impl Container<'_> {
    pub(super) fn placed(&self, found: &mut Vec<(String, String)>) {
        if let Some(path) = self.config_path
            && let Some(wrong) = target(path, true)
        {
            found.push((self.at("config_path"), format!("{path} {wrong}")));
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
            found.extend(said(mount).map(|wrong| (at.clone(), wrong)));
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
            if !is_source(path) {
                found.push((
                    self.at(&format!("rebuilt {path}")),
                    format!("{path} is not a relative path beneath its configuration directory"),
                ));
            }
        }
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

/// What is wrong with what `mount` says of the files that lie in it.
fn said(mount: &Mount) -> impl Iterator<Item = String> {
    let state = mount.state.as_ref();
    let unclear = state.is_some_and(|state| state.trim().is_empty() || state.contains('\n'));
    let outside = mount.index.as_ref().filter(|index| !is_source(index));
    [
        unclear.then(|| "does not say in one line what the service keeps there".to_owned()),
        (state.is_some() && mount.spared).then(|| {
            "says both that people put files there and that they are the service's own".to_owned()
        }),
        outside.map(|index| format!("{index} is not a relative path inside that mount")),
    ]
    .into_iter()
    .flatten()
}
