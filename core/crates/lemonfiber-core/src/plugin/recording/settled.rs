//! The container a service's recordings are taken from, as lemonfiber runs it: its
//! throwaway starting files, its library and further mounts, the internal certificate a
//! media server is handed, and the port it answers on inside its network.

use std::path::{Path, PathBuf};

use lemonfiber_contract::capabilities::FOLDER;

use crate::plugin::installed::Placed;
use crate::plugin::program::{contained, Contained, Operator, Throwaway};
use crate::ports::serving::{Bound, Serve};

/// Where the library a service takes lands inside its container.
const LIBRARY: &str = "/data";

/// The library a service takes, beside its starting files.
const DATA: &str = "data";

/// What the step that makes a service's further mounts is called where it fails.
pub(super) const MOUNTS: &str = "mounts";

/// What each further mount a service is given is named beside its starting files, before
/// its place among them.
const MOUNTED: &str = "mount-";

/// A throwaway internal certificate made out to `upstream` and written into its `copy` as
/// the core writes it for the media server, where `adapter` speaks `media.serve`, the
/// contract that hands its upstream that certificate: where the upstream's container holds
/// it, and the fingerprint it is answered by, which the run made. Nothing otherwise.
pub(super) fn internal(
    upstream: &Placed,
    adapter: &Placed,
    copy: &Throwaway,
    confined: &dyn crate::ports::filesystem::Confined,
) -> Result<Option<(String, String)>, String> {
    if !adapter.answers(
        lemonfiber_contract::capabilities::media::serve::CAPABILITY,
        lemonfiber_contract::capabilities::media::serve::MAJOR,
    ) {
        return Ok(None);
    }
    let made = crate::certificate::internal::made_for(&upstream.service)
        .and_then(|made| {
            crate::certificate::internal::written(confined, copy.path(), &made).map(|()| made)
        })
        .map_err(|unkept| unkept.to_string())?;
    let inside = Path::new(crate::project::entry::configuration(&upstream.config_path))
        .join(crate::certificate::internal::INTERNAL);
    Ok(Some((inside.display().to_string(), made.fingerprint)))
}

/// An empty library beside `copy` holding the folder the conformance cases file into,
/// where `placed` takes one; nothing otherwise.
pub(super) fn library(placed: &Placed, copy: &Throwaway) -> Result<Option<PathBuf>, String> {
    if !placed.takes_data {
        return Ok(None);
    }
    let data = copy.emptied(Path::new(DATA))?;
    let folder = Path::new(FOLDER)
        .strip_prefix(LIBRARY)
        .unwrap_or(Path::new(""));
    copy.emptied(&Path::new(DATA).join(folder))?;
    Ok(Some(data))
}

/// Each further mount install gives `placed`, as the directory beside `copy` it is served
/// from and where it lands.
fn mounted(placed: &Placed, copy: &Throwaway) -> Vec<Bound> {
    crate::project::entry::mounts(&placed.fields.mount, placed.takes_data)
        .enumerate()
        .map(|(at, mount)| Bound {
            source: copy.beside(&mount_named(at)),
            target: mount.to.clone(),
            read_only: mount.ro,
        })
        .collect()
}

/// An empty directory beside `copy` for each further mount install gives `placed`, open to
/// whoever the service is.
pub(in crate::plugin) fn mountable(placed: &Placed, copy: &Throwaway) -> Result<(), String> {
    (0..crate::project::entry::mounts(&placed.fields.mount, placed.takes_data).count())
        .try_for_each(|at| copy.emptied(&mount_named(at)).map(drop))
}

/// What the directory the further mount at `at` is served from is named beside the copy.
fn mount_named(at: usize) -> PathBuf {
    PathBuf::from(format!("{MOUNTED}{at}"))
}

/// The container a service's recordings are taken from: as lemonfiber runs it, with
/// throwaway starting files and library and its one port on the loopback interface.
pub(super) fn settled(placed: &Placed, copy: &Throwaway, data: Option<&Path>) -> Serve {
    settled_as(placed, copy, data, &Operator::recording())
}

/// The same container, run as `operator` rather than as the entry writes it where nothing
/// is set.
pub(in crate::plugin) fn settled_as(
    placed: &Placed,
    copy: &Throwaway,
    data: Option<&Path>,
    operator: &Operator,
) -> Serve {
    let Contained {
        env,
        user,
        security_opt,
        cap_drop,
        cap_add,
        pids_limit,
        read_only,
        memory,
        devices,
    } = contained(placed, operator);
    let mut binds = vec![Bound {
        source: copy.path().to_path_buf(),
        target: crate::project::entry::configuration(&placed.config_path).to_owned(),
        read_only: placed.fields.config_ro,
    }];
    binds.extend(data.map(|data| Bound {
        source: data.to_path_buf(),
        target: LIBRARY.to_owned(),
        read_only: false,
    }));
    binds.extend(mounted(placed, copy));
    Serve {
        reaching: Vec::new(),
        holds: Vec::new(),
        dns_search: Vec::new(),
        inside: placed
            .fields
            .network
            .as_ref()
            .is_some_and(|network| network.fronted),
        image: crate::plugin::program::pinned(placed),
        env,
        command: placed.fields.args.clone(),
        user,
        security_opt,
        cap_drop,
        cap_add,
        pids_limit,
        read_only,
        memory,
        devices,
        binds,
        tmpfs: crate::plugin::container::tmpfs(placed).cloned().collect(),
        listens: inside(placed),
        contract: placed
            .contract_port()
            .filter(|port| Some(*port) != inside(placed)),
        alias: placed.service.clone(),
        checked: placed.fields.checked.clone(),
    }
}

/// The port the service answers on inside its network.
pub(super) fn inside(placed: &Placed) -> Option<u16> {
    placed.listens.or_else(|| {
        placed
            .reached
            .as_ref()
            .map(crate::plugin::installed::Reached::port)
    })
}

#[cfg(test)]
mod tests;
