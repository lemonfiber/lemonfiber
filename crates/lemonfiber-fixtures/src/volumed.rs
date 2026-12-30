//! The volumes a test says the engine keeps, which of them a run copied out, and which
//! directories it had the engine read anew.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_ports::docker::{EngineVolumes, Failure, Uncopied, VolumeCopy};

/// One volume: its name, and each file it holds with what the file holds.
type Held = (String, Vec<(String, String)>);

/// An engine keeping exactly these volumes, recording each one copied out.
pub struct Volumed {
    held: Vec<Held>,
    refusing: bool,
    silent: bool,
    unfetched: Mutex<VecDeque<String>>,
    copied: Mutex<Vec<(String, String)>>,
    anew: Mutex<Vec<(PathBuf, String)>>,
}

impl Volumed {
    /// An engine keeping no volume.
    #[must_use]
    pub fn none() -> Arc<Self> {
        Self::holding(&[])
    }

    /// An engine keeping each named volume, holding these files.
    #[must_use]
    pub fn holding(held: &[(&str, &[(&str, &str)])]) -> Arc<Self> {
        Self::unfetching(&[], held)
    }

    /// An engine keeping each named volume, holding these files, and not the image one is
    /// reached through: it fails to fetch that over each of `reasons` in turn, then holds it.
    #[must_use]
    pub fn unfetching(reasons: &[&str], held: &[(&str, &[(&str, &str)])]) -> Arc<Self> {
        Arc::new(Self {
            held: held
                .iter()
                .map(|(name, files)| {
                    (
                        (*name).to_owned(),
                        files
                            .iter()
                            .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
                            .collect(),
                    )
                })
                .collect(),
            refusing: false,
            silent: false,
            unfetched: Mutex::new(reasons.iter().map(|&reason| reason.to_owned()).collect()),
            copied: Mutex::new(Vec::new()),
            anew: Mutex::default(),
        })
    }

    /// An engine keeping each named volume and refusing to hand any of them over.
    #[must_use]
    pub fn refusing(names: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            held: names
                .iter()
                .map(|name| ((*name).to_owned(), Vec::new()))
                .collect(),
            refusing: true,
            silent: false,
            unfetched: Mutex::default(),
            copied: Mutex::new(Vec::new()),
            anew: Mutex::default(),
        })
    }

    /// An engine that cannot be reached to say what it keeps.
    #[must_use]
    pub fn silent() -> Arc<Self> {
        Arc::new(Self {
            held: Vec::new(),
            refusing: false,
            silent: true,
            unfetched: Mutex::default(),
            copied: Mutex::new(Vec::new()),
            anew: Mutex::default(),
        })
    }

    /// Every volume copied out, with the image it was reached through, in order.
    #[must_use]
    pub fn handed_over(&self) -> Vec<(String, String)> {
        self.copied
            .lock()
            .map(|copied| copied.clone())
            .unwrap_or_default()
    }

    /// Every directory read anew, with the image it was reached through, in order.
    #[must_use]
    pub fn read_again(&self) -> Vec<(PathBuf, String)> {
        self.anew
            .lock()
            .map(|anew| anew.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl EngineVolumes for Volumed {
    async fn kept(&self, name: &str) -> Result<bool, Failure> {
        self.keeps(name)
    }

    async fn copied(&self, copy: &VolumeCopy<'_>) -> Result<(), Uncopied> {
        self.held_image(copy)?;
        Ok(self.handing_over(copy.name, copy.image, copy.into)?)
    }

    async fn read_anew(&self, directory: &Path, image: &str) -> Result<(), Failure> {
        self.reading(directory, image)
    }
}

impl Volumed {
    /// Record `directory` as read anew through `image`, unless this engine refuses or cannot
    /// be reached.
    fn reading(&self, directory: &Path, image: &str) -> Result<(), Failure> {
        if self.refusing || self.silent {
            return Err(failed(format!("{} was not read", directory.display())));
        }
        let _ = self
            .anew
            .lock()
            .map(|mut anew| anew.push((directory.to_path_buf(), image.to_owned())));
        Ok(())
    }

    /// Whether the volume `name` is kept, unless this engine cannot be reached.
    fn keeps(&self, name: &str) -> Result<bool, Failure> {
        if self.silent {
            return Err(Failure::Unreachable {
                reason: "the engine did not answer".to_owned(),
            });
        }
        Ok(self.held.iter().any(|(held, _)| held == name))
    }

    /// Refuse `copy` where its image is still not fetched, spending one try to fetch it.
    fn held_image(&self, copy: &VolumeCopy<'_>) -> Result<(), Uncopied> {
        let next = self
            .unfetched
            .lock()
            .ok()
            .and_then(|mut held| held.pop_front());
        match next {
            None => Ok(()),
            Some(_) if !copy.pull => Err(Uncopied::NoImage {
                image: copy.image.to_owned(),
            }),
            Some(reason) => Err(Uncopied::Unfetched { reason }),
        }
    }

    /// Write each file the volume `name` holds into `into`, unless this engine refuses.
    fn handing_over(&self, name: &str, image: &str, into: &Path) -> Result<(), Failure> {
        if self.refusing {
            return Err(failed(format!("{name} was not handed over")));
        }
        for (file, text) in self
            .held
            .iter()
            .filter(|(held, _)| held == name)
            .flat_map(|(_, files)| files)
        {
            let at = into.join(file);
            at.parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&at, text))
                .map_err(|why| failed(why.to_string()))?;
        }
        let _ = self
            .copied
            .lock()
            .map(|mut copied| copied.push((name.to_owned(), image.to_owned())));
        Ok(())
    }
}

/// What an engine that would not hand a volume over answers, saying `why`.
fn failed(why: String) -> Failure {
    Failure::Unreachable { reason: why }
}
