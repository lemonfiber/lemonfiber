//! The services' own directories on their way into an archive: handed over by the engine,
//! weighed first and then copied with the owner, group and mode of each file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::app::Ctx;
use crate::backup::Served;
use crate::copying::Meter;
use crate::error::Problem;
use crate::held::entries::{Measured, Tree};
use crate::held::passage::{Entrance, UNREAD};
use crate::held::switching::Place;
use crate::held::{keep, measured, Directory, Service};
use crate::ports::docker::{Owner, Trees, Unmoved};

use super::unread::unhanded;

/// What the directory a file with more than one name waits in is called, after the archive it
/// is for.
const SPOOL: &str = "spool";

/// The engine that hands a service's directories over, and the project they are of.
pub(crate) struct Hands<'a> {
    pub(super) engine: &'a dyn Trees,
    pub(super) project: &'a str,
}

/// One service to copy, and what a copy of it comes to.
#[derive(Debug)]
pub(super) struct Weighed {
    /// The service as the plan names it.
    pub(super) served: Served,
    /// Its directories that are there, as the engine is asked for them.
    pub(super) service: Service,
    /// What a copy of them comes to.
    pub(super) measured: Arc<Measured>,
}

impl Weighed {
    /// Whether a copy of it holds a file.
    pub(super) fn holds(&self) -> bool {
        let entries = &self.measured.taken.entries;
        entries.iter().any(|entry| entry.size.is_some())
    }
}

/// `served` as the engine is asked for it in `project`.
pub(crate) fn service(project: &str, served: &Served) -> Service {
    let directory = |item: &crate::backup::Item| Directory {
        place: Place::of(&item.source),
        tree: Tree {
            kept_as: PathBuf::from(&item.archive_path),
            left_out: item.left_out.clone(),
        },
    };
    Service {
        owner: Owner {
            project: project.to_owned(),
            service: served.name.clone(),
        },
        directories: served.directories.iter().map(directory).collect(),
    }
}

impl<'a> Hands<'a> {
    /// The engine `ctx` reaches, for the stack it runs.
    pub(crate) fn of(ctx: &'a Ctx) -> Self {
        Self {
            engine: ctx.seams.trees.as_ref(),
            project: &ctx.settings.project,
        }
    }

    /// What a copy of `served` comes to, of its directories that are there.
    ///
    /// # Errors
    ///
    /// Returns the refusal where the engine does not hand one over.
    pub(super) async fn weighed(&self, served: Served) -> Result<Weighed, Box<Problem>> {
        let service = service(self.project, &served).standing();
        let taken = if service.directories.is_empty() {
            Ok(Measured::default())
        } else {
            measured(self.engine, &service).await
        };
        let taken = taken.map_err(|why| Box::new(unhanded(&served.name, &why)))?;
        Ok(Weighed {
            served,
            service,
            measured: Arc::new(taken),
        })
    }

    /// Copy each of `services` into `entrance` as it was weighed, for the archive at `dest`.
    ///
    /// # Errors
    ///
    /// Where the engine does not hand one over, where it is not what was weighed any more,
    /// and where nobody reads the other end.
    pub(super) async fn passed(
        &self,
        services: &[Weighed],
        dest: &Path,
        meter: Arc<dyn Meter>,
        entrance: Entrance,
    ) -> Result<(), Unmoved> {
        let mut into = tar::Builder::new(entrance);
        let spool = spool(dest);
        for one in services
            .iter()
            .filter(|one| !one.service.directories.is_empty())
        {
            if one.measured.repeats() {
                lemonfiber_platform::fs::private_directory(&spool, true)
                    .map_err(|error| here(&error))?;
            }
            let copied = keep(
                self.engine,
                &one.service,
                Arc::clone(&one.measured),
                spool.clone(),
                into,
                Arc::clone(&meter),
            )
            .await;
            let _ = std::fs::remove_dir_all(&spool);
            into = copied?;
        }
        into.into_inner()
            .and_then(Entrance::done)
            .map_err(|error| here(&error))
    }
}

/// Where a file with more than one name waits while the archive at `dest` is written.
fn spool(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(SPOOL);
    dest.with_file_name(name)
}

/// Take away what a copy that was cut off left waiting in the backups directory `dir`.
pub(super) fn swept(dir: &Path) {
    let left = std::fs::read_dir(dir).into_iter().flatten().flatten();
    for path in left.map(|entry| entry.path()) {
        if path.extension().is_some_and(|kind| kind == SPOOL) {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

/// Whether `why` is only that the archive of the copy was given up, so what gave it up is the
/// cause.
pub(super) fn is_unread(why: &Unmoved) -> bool {
    matches!(why, Unmoved::Here { reason } if reason == UNREAD)
}

/// What this machine said of `error`.
fn here(error: &std::io::Error) -> Unmoved {
    Unmoved::Here {
        reason: error.to_string(),
    }
}
