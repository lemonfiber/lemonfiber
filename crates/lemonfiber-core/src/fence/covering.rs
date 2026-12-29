//! Whether an image leads something mounted in its containers over the program that holds a
//! service back until the network it runs in is closed, as the engine answered it.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::WAITING_IN;
use crate::ports::docker::{Led, Lying};

/// Where what is mounted in the containers of one image lies, as the engine last answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Looked {
    /// Each path the engine was asked about.
    asked: BTreeSet<String>,
    /// What it answered.
    lying: Lying,
}

/// A mount an image leads over the waiting program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Covered {
    /// The plugin whose service runs the image, or none where the stack carries it.
    pub plugin: Option<String>,
    /// The path the mount is asked for at.
    pub path: String,
    /// Where the image leads it.
    pub to: String,
}

impl Looked {
    /// What the engine answered, `lying`, asked about each of `asked`.
    #[must_use]
    pub const fn at(asked: BTreeSet<String>, lying: Lying) -> Self {
        Self { asked, lying }
    }

    /// Whether the engine was asked about every path of `mounted`.
    #[must_use]
    pub fn answers(&self, mounted: &BTreeSet<String>) -> bool {
        mounted.is_subset(&self.asked)
    }

    /// The first link of the image that puts something mounted at one of `mounted`, or a
    /// volume the image declares, over the waiting program, or that leads that program away.
    #[must_use]
    pub fn covering(&self, mounted: &BTreeSet<String>) -> Option<&Led> {
        self.lying.led.iter().find(|led| {
            let fills = mounted.contains(&led.path) || self.lying.volumes.contains(&led.path);
            led.path == WAITING_IN || (fills && over(&led.to))
        })
    }
}

/// Whether what is mounted at `to` covers the waiting program or a part of its folder.
fn over(to: &str) -> bool {
    let (to, program) = (Path::new(to), Path::new(WAITING_IN));
    to.starts_with(program) || program.starts_with(to)
}

impl Covered {
    /// That `service` was not started, and what its image does.
    #[must_use]
    pub fn summary(&self, service: &str) -> String {
        format!(
            "{service} was not started: its image leads {} to the place where lemonfiber mounts \
             the program that holds {service} back until its network is closed",
            self.path
        )
    }

    /// What starting `service` would come to, and that nothing else was touched.
    #[must_use]
    pub fn meaning(&self, service: &str) -> String {
        format!(
            "What is mounted at {} would take that program's place, and {service} could reach \
             the internet before then. Nothing else was stopped, and no setting allows it.",
            self.path
        )
    }

    /// What removes the image.
    #[must_use]
    pub fn remedy(&self) -> String {
        self.plugin.as_ref().map_or_else(
            || "Update lemonfiber, which carries that image: lemonfiber update self".to_owned(),
            |plugin| {
                format!(
                    "Remove the plugin: lemonfiber plugin remove {plugin}, or ask whoever made \
                     it for an image without that link"
                )
            },
        )
    }

    /// All of it, as one line.
    #[must_use]
    pub fn why(&self, service: &str) -> String {
        format!(
            "{}. {} {}",
            self.summary(service),
            self.meaning(service),
            self.remedy()
        )
    }
}

#[cfg(test)]
mod tests;
