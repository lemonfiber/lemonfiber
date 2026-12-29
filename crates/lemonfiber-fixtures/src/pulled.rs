//! The images a test says this machine has pulled.
//!
//! Apart from the engine fake for the reason the port is apart from the engine: what
//! a test varies here is who is standing on an image, and nothing else about an
//! engine bears on it.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_ports::docker::{Failure, Image, Images, Led, Lying, Start};

/// An engine that has pulled exactly these images, or one that will not say.
pub struct Pulled {
    held: Vec<Image>,
    unreachable: Option<String>,
    identified: Vec<(String, String)>,
    root: Option<String>,
    starts: Option<Start>,
    lying: Option<Lying>,
}

impl Pulled {
    /// An engine holding no image it was told of, each it is asked about starting with its own
    /// init and leading nothing elsewhere.
    fn plain() -> Self {
        Self {
            held: Vec::new(),
            unreachable: None,
            identified: Vec::new(),
            root: None,
            starts: Some(init()),
            lying: Some(Lying::default()),
        }
    }

    /// An engine holding exactly these images.
    #[must_use]
    pub fn holding(held: Vec<Image>) -> Arc<Self> {
        Arc::new(Self {
            held,
            ..Self::plain()
        })
    }

    /// An engine holding exactly these images that keeps what it pulls under `root`.
    #[must_use]
    pub fn keeping(held: Vec<Image>, root: &str) -> Arc<Self> {
        Arc::new(Self {
            held,
            root: Some(root.to_owned()),
            ..Self::plain()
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
            identified: identified
                .iter()
                .map(|(reference, id)| ((*reference).to_owned(), (*id).to_owned()))
                .collect(),
            ..Self::plain()
        })
    }

    /// An engine holding no image, and none it could pull, so it says of none how it starts.
    #[must_use]
    pub fn startless() -> Arc<Self> {
        Arc::new(Self {
            starts: None,
            ..Self::plain()
        })
    }

    /// An engine holding any image, each naming nothing to run.
    #[must_use]
    pub fn nameless() -> Arc<Self> {
        Arc::new(Self {
            starts: Some(Start::default()),
            ..Self::plain()
        })
    }

    /// An engine holding any image, each leading the first path of each of `led` to the second.
    #[must_use]
    pub fn leading(led: &[(&str, &str)]) -> Arc<Self> {
        Arc::new(Self {
            lying: Some(Lying {
                volumes: Vec::new(),
                led: led
                    .iter()
                    .map(|(path, to)| Led {
                        path: (*path).to_owned(),
                        to: (*to).to_owned(),
                    })
                    .collect(),
            }),
            ..Self::plain()
        })
    }

    /// An engine holding any image, and saying of none where what is mounted in it lies.
    #[must_use]
    pub fn unlooked() -> Arc<Self> {
        Arc::new(Self {
            lying: None,
            ..Self::plain()
        })
    }

    /// An engine that will not answer, in its own words.
    #[must_use]
    pub fn unreachable(reason: &str) -> Arc<Self> {
        Arc::new(Self {
            unreachable: Some(reason.to_owned()),
            ..Self::plain()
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

    async fn started(&self, _: &str, _: bool) -> Result<Option<Start>, Failure> {
        listed(self).map(|_| self.starts.clone())
    }

    async fn lying(&self, reference: &str, _: &[String]) -> Result<Lying, Failure> {
        listed(self)?;
        self.lying.clone().ok_or_else(|| Failure::Unreachable {
            reason: format!("nothing is said of {reference}"),
        })
    }

    async fn kept_at(&self) -> Result<Option<String>, Failure> {
        listed(self).map(|_| self.root.clone())
    }
}

/// How a container of any image this fixture holds or pulls starts: its own init.
fn init() -> Start {
    Start {
        entrypoint: vec!["/init".to_owned()],
        command: Vec::new(),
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
