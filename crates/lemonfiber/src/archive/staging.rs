//! Reading an archive to its end before anything is replaced, and unpacking what is not a
//! service's own beside what it is to replace.
//!
//! The manifest is read from the same archive as the entries and cannot vouch for them, so
//! every entry is judged by itself: where it lies, what it is and where it would land.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use flate2::read::GzDecoder;
use lemonfiber_core::archive::{Beside, Fault};
use lemonfiber_core::backup::Area;
use lemonfiber_core::copying::Meter;
use lemonfiber_core::held::switching::Place;
use tar::EntryType;

use super::unpack::{contained, fault, free_bytes, remove_any, unpacking, unwritten};
use super::MANIFEST;

/// What one entry of an archive is to a restore.
enum Entry<'a> {
    /// It says nothing of the disk.
    Passed,
    /// It is of a service's own directory, which the engine unpacks.
    Served(String),
    /// It is staged in the directory `target`, at `rest` beneath it.
    Ours {
        target: &'a Path,
        rest: PathBuf,
        name: PathBuf,
    },
}

/// Read the archive at `src` to its end, and stage each entry that is not a service's own
/// inside the target of its area, as [`lemonfiber_core::archive::Reader::staged`] says. Once
/// whoever waited for it has `left` it stops before the next entry, with what it staged gone.
pub(super) fn staged(
    src: &Path,
    areas: &[Area],
    time: u64,
    (meter, left): (&dyn Meter, &AtomicBool),
) -> Result<Beside, Fault> {
    let whole = weighed(src, left)?;
    for area in areas {
        has_room(&area.target, whole)?;
    }
    meter.whole(whole);
    let mut beside = Beside::default();
    let unpacked = unpacked(src, areas, time, (meter, left), &mut beside);
    beside.discarded.retain(|gone| remove_any(gone).is_err());
    if let Err(fault) = unpacked {
        for place in &beside.places {
            let _ = remove_any(&place.staged());
        }
        return Err(fault);
    }
    let order = |place: &Place| areas.iter().position(|area| area.target == place.at());
    beside.places.sort_by_key(order);
    Ok(beside)
}

/// Whether anybody waits for it still.
///
/// # Errors
///
/// Where whoever did has `left`.
fn waited_for(left: &AtomicBool) -> Result<(), Fault> {
    if left.load(Ordering::Relaxed) {
        return Err(Fault::new("the restore was ended"));
    }
    Ok(())
}

/// Whether the volume `target` is on has room for `whole` bytes.
///
/// # Errors
///
/// A fault raised writing where it has not.
pub(super) fn has_room(target: &Path, whole: u64) -> Result<(), Fault> {
    let free = free_bytes(target);
    if free >= whole {
        return Ok(());
    }
    let short = format!("{}: needs {whole} bytes, {free} free", target.display());
    Err(Fault::new(short).while_writing())
}

/// The bytes of every file the archive at `src` holds beside its manifest.
fn weighed(src: &Path, left: &AtomicBool) -> Result<u64, Fault> {
    let file = File::open(src).map_err(fault)?;
    let mut whole: u64 = 0;
    for entry in tar::Archive::new(GzDecoder::new(file))
        .entries()
        .map_err(fault)?
    {
        waited_for(left)?;
        let entry = entry.map_err(fault)?;
        if entry.path().map_err(fault)? != Path::new(MANIFEST) {
            whole = whole.saturating_add(entry.size());
        }
    }
    Ok(whole)
}

/// Stage what the archive at `src` holds of `areas`, noting in `beside` what it staged and
/// which services it holds.
fn unpacked(
    src: &Path,
    areas: &[Area],
    time: u64,
    (meter, left): (&dyn Meter, &AtomicBool),
    beside: &mut Beside,
) -> Result<(), Fault> {
    let file = File::open(src).map_err(fault)?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    archive.set_mask(0o077);
    let mut holds_file = false;
    for entry in archive.entries().map_err(fault)? {
        waited_for(left)?;
        let mut entry = entry.map_err(fault)?;
        let judged = judged(&entry, areas)?;
        let is_file = entry.header().entry_type() == EntryType::Regular;
        let (target, rest, name) = match judged {
            Entry::Passed => continue,
            Entry::Served(service) => {
                holds_file |= is_file;
                beside.served.insert(service);
                continue;
            }
            Entry::Ours { target, rest, name } => (target, rest, name),
        };
        holds_file |= is_file;
        meter.writing(&name.to_string_lossy());
        let out = begun(target, time, beside)?.join(&rest);
        if is_file {
            out.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .map_err(unwritten(&out))?;
            let size = entry.size();
            entry.unpack(&out).map_err(unpacking)?;
            meter.wrote(size);
        } else {
            fs::create_dir_all(&out).map_err(unwritten(&out))?;
        }
    }
    std::io::copy(&mut archive.into_inner(), &mut std::io::sink()).map_err(fault)?;
    if holds_file {
        Ok(())
    } else {
        Err(Fault::new("the archive holds no file to restore"))
    }
}

/// Where what goes into `target` is staged, made and noted in `beside` the first time, with
/// what an act that was cut off left there put right before it.
fn begun(target: &Path, time: u64, beside: &mut Beside) -> Result<PathBuf, Fault> {
    let place = Place::merged(target.to_path_buf());
    let staged = place.staged();
    if beside.places.contains(&place) {
        return Ok(staged);
    }
    let left = Place::found(std::slice::from_ref(&place), time).map_err(unwritten(target))?;
    beside.earlier.extend(left.kept);
    beside.discarded.extend(left.discarded);
    lemonfiber_platform::fs::private_directory(&staged, true).map_err(unwritten(&staged))?;
    beside.places.push(place);
    Ok(staged)
}

/// What `entry` is to a restore of `areas`.
///
/// # Errors
///
/// The refusal of an entry that would land outside where it may, or that is neither a file nor
/// a directory.
fn judged<'a, R: Read>(entry: &tar::Entry<'_, R>, areas: &'a [Area]) -> Result<Entry<'a>, Fault> {
    let path = entry.path().map_err(fault)?.into_owned();
    if path == Path::new(MANIFEST) {
        return Ok(Entry::Passed);
    }
    if !contained(&path) {
        return Err(refused(&path, "would be written outside its area"));
    }
    let name: PathBuf = path
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    if name.as_os_str().is_empty() {
        return Ok(Entry::Passed);
    }
    let rest: PathBuf = name.components().skip(1).collect();
    let kind = entry.header().entry_type();
    let Some(area) = areas.iter().find(|area| name.starts_with(&area.within)) else {
        return Err(refused(
            &name,
            "lies outside every area this restore writes",
        ));
    };
    let lands = area.target.join(&rest);
    if areas.iter().any(|other| {
        other.target != area.target
            && other.target.starts_with(&area.target)
            && lands.starts_with(&other.target)
    }) {
        return Err(refused(
            &name,
            "would be written where another area is restored",
        ));
    }
    if !matches!(kind, EntryType::Regular | EntryType::Directory) {
        return Err(refused(
            &name,
            &format!("is a {kind:?}, not a file or directory"),
        ));
    }
    if let Some(service) = area.is_served.then(|| of_service(&rest)).flatten() {
        if kind == EntryType::Directory || rest.components().count() > 1 {
            return Ok(Entry::Served(service));
        }
        return Err(refused(
            &name,
            "is a file where a service's own directory belongs",
        ));
    }
    let mut within = rest.components();
    if within
        .next()
        .is_some_and(|first| Place::is_reserved(first.as_os_str()))
    {
        return Err(refused(&name, "has a name only a restore gives"));
    }
    if kind == EntryType::Regular && rest.as_os_str().is_empty() {
        return Err(refused(&name, "is a file where an area belongs"));
    }
    Ok(Entry::Ours {
        target: &area.target,
        rest,
        name,
    })
}

/// The service whose own directory holds what lies at `rest` beneath an area of them, or
/// nothing where no service could be called that.
fn of_service(rest: &Path) -> Option<String> {
    let first = rest.components().next()?.as_os_str().to_str()?;
    Area::names_a_service(first).then(|| first.to_owned())
}

/// The refusal of the archive's entry `name`, which `why` says.
fn refused(name: &Path, why: &str) -> Fault {
    Fault::refused(name, format!("the archive entry {} {why}", name.display()))
}
