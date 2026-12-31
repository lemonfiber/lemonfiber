//! What this machine says of its mounts and of the processes on it.
//!
//! `sysinfo` lives here and nowhere else in this crate, which an architecture test enforces.

use std::ffi::OsStr;
use std::path::Path;

use lemonfiber_ports::filesystem::Mount;
use sysinfo::{
    DiskRefreshKind, Disks, Pid, Process, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate,
    System, UpdateKind,
};

/// The mount a path sits on, with its space read and no other mount's.
pub(crate) fn mounts_of(path: &Path) -> Vec<Mount> {
    let mut disks: Vec<sysinfo::Disk> =
        Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing())
            .map(Vec::from)
            .unwrap_or_default();
    let chosen = disks
        .iter_mut()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count());
    chosen
        .into_iter()
        .map(|disk| {
            disk.refresh_specifics(DiskRefreshKind::nothing().with_storage());
            Mount {
                point: disk.mount_point().to_path_buf(),
                kind: disk.file_system().to_string_lossy().into_owned(),
                removable: disk.is_removable(),
                available: disk.available_space(),
                total: disk.total_space(),
            }
        })
        .collect()
}

/// Whether one variable, its name and value, is a mark.
type Marks<'a> = &'a dyn Fn(&OsStr) -> bool;

/// Whether a process carries a mark in its environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marked {
    /// It does.
    Carries,
    /// It does not.
    Without,
    /// Its environment could not be read.
    Unread,
}

/// One process that has not ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// The number the platform gave it.
    pub pid: u32,
    /// The process that started it, or that took it over once that one ended.
    pub parent: Option<u32>,
    /// When it started, in whole seconds since the epoch.
    pub started: u64,
    /// What the platform calls it.
    pub name: String,
    /// The user it runs as, written so that two of one user read alike.
    pub user: Option<String>,
    /// Whether it carries the mark asked about.
    pub marked: Marked,
}

/// When this machine started, in whole seconds since the epoch, as its clock counts it now.
pub(crate) fn booted() -> u64 {
    System::boot_time().unwrap_or_default()
}

/// Every process on this machine that has not ended, and whether it carries `mark`; nothing
/// where the machine does not say, which a list without this process is too.
pub(crate) fn processes(mark: &str) -> Option<Vec<Listed>> {
    processes_with(&|one| one == OsStr::new(mark))
}

/// The same, a process carrying the mark where a variable of its environment, its name and
/// value, is one that `marks`.
pub(crate) fn processes_with(marks: Marks<'_>) -> Option<Vec<Listed>> {
    let listed = read(ProcessesToUpdate::All, marks);
    let us = std::process::id();
    listed.iter().any(|one| one.pid == us).then_some(listed)
}

/// The process `pid`, where there is one that has not ended, and whether it carries `mark`.
pub(crate) fn process(pid: u32, mark: &str) -> Option<Listed> {
    let one = [Pid::from_u32(pid)];
    read(ProcessesToUpdate::Some(&one), &|one| {
        one == OsStr::new(mark)
    })
    .into_iter()
    .find(|listed| listed.pid == pid)
}

/// Those of `which` that have not ended.
fn read(which: ProcessesToUpdate<'_>, marks: Marks<'_>) -> Vec<Listed> {
    System::new()
        .map(|system| running(system, which, marks))
        .unwrap_or_default()
}

/// Those of `which` that `system` says have not ended.
fn running(mut system: System, which: ProcessesToUpdate<'_>, marks: Marks<'_>) -> Vec<Listed> {
    let what = ProcessRefreshKind::nothing()
        .without_tasks()
        .with_user(UpdateKind::Always)
        .with_environ(UpdateKind::Always);
    system.refresh_processes_specifics(which, true, what);
    system
        .processes()
        .values()
        .filter(|process| {
            !matches!(
                process.status(),
                ProcessStatus::Zombie | ProcessStatus::Dead
            )
        })
        .map(|process| listed(process, marks))
        .collect()
}

/// `process` as it is listed here.
fn listed(process: &Process, marks: Marks<'_>) -> Listed {
    let environment = process.environ();
    Listed {
        pid: process.pid().as_u32(),
        parent: process.parent().map(Pid::as_u32),
        started: process.start_time(),
        name: process.name().to_string_lossy().into_owned(),
        user: process.user_id().map(|user| format!("{user:?}")),
        marked: if environment.is_empty() {
            Marked::Unread
        } else if environment.iter().any(|one| marks(one)) {
            Marked::Carries
        } else {
            Marked::Without
        },
    }
}

#[cfg(test)]
mod tests;
