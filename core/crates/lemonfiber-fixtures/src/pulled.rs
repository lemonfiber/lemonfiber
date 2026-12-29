//! The images a test says this machine has pulled.
//!
//! Apart from the engine fake for the reason the port is apart from the engine: what
//! a test varies here is who is standing on an image, and nothing else about an
//! engine bears on it.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_ports::docker::{Failure, Image, Images};

/// An engine that has pulled exactly these images, or one that will not say.
pub struct Pulled {
    held: Vec<Image>,
    unreachable: Option<String>,
    identified: Vec<(String, String)>,
    root: Option<String>,
}

impl Pulled {
    /// An engine holding exactly these images.
    #[must_use]
    pub fn holding(held: Vec<Image>) -> Arc<Self> {
        Arc::new(Self {
            held,
            unreachable: None,
            identified: Vec::new(),
            root: None,
        })
    }

    /// An engine holding exactly these images that keeps what it pulls under `root`.
    #[must_use]
    pub fn keeping(held: Vec<Image>, root: &str) -> Arc<Self> {
        Arc::new(Self {
            held,
            unreachable: None,
            identified: Vec::new(),
            root: Some(root.to_owned()),
        })
    }

    /// An engine holding an image for each reference of `identified`, of the id beside it, and
    /// no other.
    #[must_use]
    pub fn identifying(identified: &[(&str, &str)]) -> Arc<Self> {
        Arc::new(Self {
            held: identified
                .iter()
                .map(|(reference, _)| Self::image(reference, 0, &[]))
                .collect(),
            unreachable: None,
            identified: identified
                .iter()
                .map(|(reference, id)| ((*reference).to_owned(), (*id).to_owned()))
                .collect(),
            root: None,
        })
    }

    /// An engine that will not answer, in its own words.
    #[must_use]
    pub fn unreachable(reason: &str) -> Arc<Self> {
        Arc::new(Self {
            held: Vec::new(),
            unreachable: Some(reason.to_owned()),
            identified: Vec::new(),
            root: None,
        })
    }

    /// One image, its size, and the projects standing on it.
    #[must_use]
    pub fn image(tag: &str, bytes: u64, projects: &[&str]) -> Image {
        Image {
            tags: vec![tag.to_owned()],
            bytes,
            projects: projects.iter().map(|name| (*name).to_owned()).collect(),
        }
    }
}

#[async_trait]
impl Images for Pulled {
    async fn images(&self) -> Result<Vec<Image>, Failure> {
        listed(self)
    }

    async fn identified(&self, reference: &str) -> Result<Option<String>, Failure> {
        listed(self).map(|_| {
            self.identified
                .iter()
                .find(|(named, _)| named == reference)
                .map(|(_, id)| id.clone())
        })
    }

    async fn kept_at(&self) -> Result<Option<String>, Failure> {
        listed(self).map(|_| self.root.clone())
    }
}

/// What this fixture holds, or the unreachability it was built to report.
fn listed(pulled: &Pulled) -> Result<Vec<Image>, Failure> {
    match &pulled.unreachable {
        Some(reason) => Err(Failure::Unreachable {
            reason: reason.clone(),
        }),
        None => Ok(pulled.held.clone()),
    }
}

#[cfg(test)]
mod tests;
