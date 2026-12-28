//! The gzip-compressed tar a configuration backup lives in.
//!
//! The core decides what a backup holds and whether one can be restored; this is
//! the only code that turns those decisions into bytes on a disk — packing the
//! chosen trees, measuring the room they need, and reading them back. It lives in
//! the binary, beside the other real-world adapters, so the crate that reasons
//! about backups keeps no dependency on how a `.tar.gz` is written.
//!
//! Two things it does not delegate to the manifest: on the way out it refuses to
//! overwrite an archive already there and swaps the finished file into place
//! atomically; on the way back it sanitises every real archive entry itself —
//! rejecting one whose path escapes its area or that is a symlink or hardlink —
//! because the manifest is read from the same untrusted archive and cannot vouch
//! for the bytes beside it.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use lemonfiber_core::archive::{Archive, Contents, Fault, Found, Reader, Ready, Space};
use lemonfiber_core::backup::{Existing, Item, Manifest};
use lemonfiber_core::copying::Meter;
use lemonfiber_core::held::passage::Exit;
use lemonfiber_core::held::switching::is_ours;
use lemonfiber_core::instant::Instant;

/// Where the manifest rides inside the archive.
const MANIFEST: &str = "manifest.json";

/// The name a half-written archive ends in, and an area being restored is staged under
/// inside its target.
const STAGING: &str = "restoring";

/// How hard an archive is compressed: the fastest level there is.
///
/// A backup is taken with the whole stack down when an update takes one, so the time
/// it takes is the household's downtime, and a service database compresses well at
/// any level. The default level spends several times as long for a file a little
/// smaller.
const LEVEL: Compression = Compression::fast();

mod unpack;

use unpack::{
    aside_of, beneath, fault, free_bytes, holds, left_aside, remove_any, something, stage,
    staging_for, unwritten, write_staging,
};

/// A backup archive on the local filesystem, as a gzip-compressed tar.
pub struct Tar;

/// Build an archive at `dest` and swap it into place, or leave nothing behind.
///
/// The part a capture and a support bundle keep identically, and so neither should own:
/// refuse one already there, write to a temporary name beside the target, and rename over
/// it only once it is whole and flushed to the disk, so an archive a power cut leaves under
/// its own name is a whole one. A stop part-way leaves the partial file under its staging
/// suffix rather than a truncated archive a later listing — or a worried operator — would
/// take for a good one.
///
/// What differs between the two is only what goes inside, which is `pack`'s to say. The
/// `kind` is what the archive is called when one is already there, because "a backup
/// already exists" and "a bundle already exists" send an operator to different places.
fn atomically(
    dest: &Path,
    kind: &str,
    pack: impl FnOnce(&mut tar::Builder<GzEncoder<File>>) -> std::io::Result<()>,
) -> Result<(), Fault> {
    if dest.exists() {
        return Err(Fault::new(format!(
            "a {kind} already exists at {}",
            dest.display()
        )));
    }
    // No branch on whether there is a parent: `parent()` is empty for a bare filename and
    // absent only for a root path, and `create_dir_all` treats both as nothing to do. The
    // wrapper this replaces left its own closing brace as a line no test could reach.
    own_dir(dest.parent().unwrap_or(dest)).map_err(fault)?;

    let staging = write_staging(dest);
    let _ = fs::remove_file(&staging);

    let result = (|| {
        let file = own_file(&staging)?;
        let encoder = GzEncoder::new(file, LEVEL);
        let mut builder = tar::Builder::new(encoder);
        pack(&mut builder)?;
        builder.into_inner()?.finish()?.sync_all()
    })();

    if let Err(error) = result {
        let _ = fs::remove_file(&staging);
        return Err(fault(error));
    }
    fs::rename(&staging, dest).map_err(fault)?;
    let _ = lemonfiber_platform::fs::sync_directory(dest.parent().unwrap_or(dest));
    Ok(())
}

/// A directory and everything beneath it that is a directory or a file, in name order,
/// apart from what `left_out` names.
///
/// Written out rather than handed to `append_dir_all`, which follows a link to what it
/// points at. A link is left out altogether rather than kept as a link: a restore
/// refuses one, and a link is not something lemonfiber wrote. So is anything that is
/// neither a file nor a directory, which no service keeps its configuration in.
fn walked(
    builder: &mut tar::Builder<GzEncoder<File>>,
    name: &Path,
    source: &Path,
    left_out: &[PathBuf],
    meter: &dyn Meter,
) -> std::io::Result<()> {
    meter.writing(&name.to_string_lossy());
    builder.append_dir(name, source)?;
    let mut entries = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        if left_out.contains(&entry.path()) {
            continue;
        }
        let kind = entry.file_type()?;
        let at = name.join(entry.file_name());
        if kind.is_dir() {
            walked(builder, &at, &entry.path(), left_out, meter)?;
        } else if kind.is_file() {
            file_metered(builder, &entry.path(), &at, meter)?;
        }
    }
    Ok(())
}

/// One file at `path`, appended as `at` with its bytes told to `meter` as they are read.
///
/// Opened without following a link, so a link put in a file's place after the walk read it
/// fails the capture rather than carrying what it points at.
fn file_metered(
    builder: &mut tar::Builder<GzEncoder<File>>,
    path: &Path,
    at: &Path,
    meter: &dyn Meter,
) -> std::io::Result<()> {
    meter.writing(&at.to_string_lossy());
    let file = lemonfiber_platform::fs::unfollowed(fs::OpenOptions::new().read(true)).open(path)?;
    let mut header = tar::Header::new_gnu();
    header.set_metadata_in_mode(&file.metadata()?, tar::HeaderMode::Complete);
    builder.append_data(&mut header, at, Metered { inner: file, meter })
}

/// A reader whose bytes are told to a [`Meter`] as they are read.
struct Metered<'meter, R> {
    inner: R,
    meter: &'meter dyn Meter,
}

impl<R: Read> Read for Metered<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.meter.wrote(u64::try_from(read).unwrap_or(u64::MAX));
        Ok(read)
    }
}

/// The archive itself, created readable by its owner alone.
///
/// The mode goes on at creation rather than after, so the bytes are never even briefly
/// world-readable — the same reason the core's configuration store opens the settings
/// file this way. A `.tar.gz` of a configuration directory holds everything that
/// directory holds, so the container has to be as private as the tightest thing inside
/// it; the entry modes below say what an extracted file gets and say nothing about who
/// may read the archive.
fn own_file(path: &Path) -> std::io::Result<File> {
    lemonfiber_platform::fs::owner_only(
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true),
    )
    .open(path)
}

/// The directory archives are kept in, private to its owner.
///
/// The mode is set as it is created, so a parent this does not own — a home directory, a
/// mount point — is left exactly as it was.
fn own_dir(dir: &Path) -> std::io::Result<()> {
    lemonfiber_platform::fs::private_directory(dir, true)
}

/// One entry whose bytes are in hand, held at a mode nobody else can read.
///
/// This is the mode an extracted file gets, and it is not what protects the archive: the
/// container's own mode is [`own_file`]'s to set. Both archives carry the operator's own
/// configuration — one of them redacted, both of them theirs — and a mode nobody sets is a
/// mode the umask chose.
fn held(
    builder: &mut tar::Builder<GzEncoder<File>>,
    name: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_size(body.len() as u64);
    header.set_mode(lemonfiber_platform::fs::OWNER_FILE);
    header.set_cksum();
    builder.append_data(&mut header, name, body)
}

/// Where on this machine each path an item leaves out is, and what a restore put aside
/// there.
fn skipped(item: &Item) -> Vec<PathBuf> {
    let aside = fs::read_dir(&item.source)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| is_ours(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path());
    item.left_out
        .iter()
        .map(|path| item.source.join(path))
        .chain(aside)
        .collect()
}

/// The bytes `item` comes to, its own source followed where it is a link.
fn weighed(item: &Item) -> u64 {
    if item.source.is_dir() {
        beneath(&item.source, &skipped(item))
    } else {
        fs::metadata(&item.source).map_or(0, |meta| meta.len())
    }
}

/// What each of `items` holds to copy.
fn looked(items: &[Item]) -> Vec<Found> {
    items
        .iter()
        .map(|item| {
            holds(&item.source, &skipped(item)).unwrap_or_else(|error| Found::Unsettled {
                why: format!("{}: {error}", item.source.display()),
            })
        })
        .collect()
}

/// Every entry of the services' copy `from`, appended with the owner and mode it has there,
/// and the copy read to its end, so one that broke off is an error.
fn passed(builder: &mut tar::Builder<GzEncoder<File>>, mut from: Exit) -> std::io::Result<()> {
    for entry in tar::Archive::new(&mut from).entries()? {
        let entry = entry?;
        let (mut header, name) = (entry.header().clone(), entry.path()?.into_owned());
        builder.append_data(&mut header, name, entry)?;
    }
    std::io::copy(&mut from, &mut std::io::sink())?;
    Ok(())
}

/// What `items` name, each appended under its own path inside the archive.
///
/// A link beneath one is never followed: these are directories containers write to, and a link planted
/// in one would carry whatever it points at into an archive the operator keeps and
/// restores.
fn packed(
    builder: &mut tar::Builder<GzEncoder<File>>,
    items: &[Item],
    meter: &dyn Meter,
) -> std::io::Result<()> {
    builder.follow_symlinks(false);
    for item in items {
        let at = Path::new(&item.archive_path);
        if fs::metadata(&item.source)?.is_dir() {
            walked(builder, at, &item.source, &skipped(item), meter)?;
        } else {
            file_metered(builder, &fs::canonicalize(&item.source)?, at, meter)?;
        }
    }
    Ok(())
}

/// One archive operation, on a thread that is allowed to block.
///
/// Everything below is `tar`, `flate2` and the filesystem, and none of them has an
/// asynchronous form — nor wants one. An archive is a single long operation over a whole
/// tree, and the runtime thread it would otherwise sit on is every other task waiting.
///
/// Handed over once per operation rather than once per call, because a capture is
/// thousands of reads and writes and there is nothing to answer in between. Only the
/// crossing is paid for, and it is paid for once.
async fn away<T>(work: impl FnOnce() -> Result<T, Fault> + Send + 'static) -> Result<T, Fault>
where
    T: Send + 'static,
{
    tokio::task::spawn_blocking(work).await.map_err(fault)?
}

/// Every archive already in a directory, newest last.
fn listed(dir: &Path) -> Result<Vec<Existing>, Fault> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        // No backups directory yet is no backups, not a fault.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(fault(error)),
    };

    let mut backups = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".tar.gz") {
            continue;
        }
        // Ordered by the file's own modified time, rendered fixed-width so the
        // strings sort in the same order the times do — the freshest last.
        let created_at = entry
            .metadata()
            .ok()
            .and_then(|meta| meta.modified().ok())
            .map_or(Instant::EPOCH, Instant::of);
        backups.push(Existing { name, created_at });
    }
    Ok(backups)
}

/// One archive taken away.
fn removed(path: &Path) -> Result<(), Fault> {
    fs::remove_file(path).map_err(fault)
}

/// The bytes an archive holds once it is unpacked from its compression.
fn unpacked(src: &Path) -> Result<u64, Fault> {
    let file = File::open(src).map_err(fault)?;
    std::io::copy(&mut GzDecoder::new(file), &mut std::io::sink()).map_err(fault)
}

/// The manifest riding inside an archive.
fn manifest_in(src: &Path) -> Result<Manifest, Fault> {
    let file = File::open(src).map_err(fault)?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    for entry in archive.entries().map_err(fault)? {
        let mut entry = entry.map_err(fault)?;
        let path = entry.path().map_err(fault)?.into_owned();
        if path == Path::new(MANIFEST) {
            return serde_json::from_reader(&mut entry).map_err(fault);
        }
    }
    Err(Fault::new("the archive holds no manifest"))
}

/// Unpack each named area beside its target, run `ready`, and commit only once all of them
/// landed and `ready` passed.
fn extracted(
    src: &Path,
    targets: &[(String, PathBuf)],
    meter: &dyn Meter,
    ready: Ready,
) -> Result<(), Fault> {
    meter.whole(unpacked(src)?);
    // Each area is unpacked into a staging directory inside its target first; what the
    // targets hold is not touched until every entry has been read and found safe,
    // so a corrupt or hostile archive is refused with nothing overwritten.
    let plan: Vec<(&str, &Path, PathBuf)> = targets
        .iter()
        .map(|(area, target)| (area.as_str(), target.as_path(), staging_for(target)))
        .collect();
    // Cleared whatever shape an interrupted run left it in. A stop part-way can
    // leave a staging that is a file rather than a directory, and clearing only
    // directories would wedge every later restore of that area: `stage` would
    // then be creating directories underneath a regular file.
    for (_, _, staging) in &plan {
        let _ = remove_any(staging);
    }

    let staged = stage(src, &plan, meter)
        .and_then(|()| something(&plan))
        .and_then(|()| left_aside(&plan))
        .and_then(|()| ready(&beside(&plan)));
    if let Err(error) = staged {
        cleared(&plan);
        return Err(error);
    }

    committed(&plan).inspect_err(|fault| {
        if !fault.committed {
            cleared(&plan);
        }
    })
}

/// Each directory `plan` replaces, with where its copy is staged.
fn beside(plan: &[(&str, &Path, PathBuf)]) -> Vec<(PathBuf, PathBuf)> {
    plan.iter()
        .map(|(_, target, staging)| (target.to_path_buf(), staging.clone()))
        .collect()
}

/// Remove every staging of `plan`, whatever shape it is in.
fn cleared(plan: &[(&str, &Path, PathBuf)]) {
    for (_, _, staging) in plan {
        let _ = remove_any(staging);
    }
}

/// Commit each staged area of `plan` over its target, in order, one top-level child at a
/// time, moving any existing child aside and deleting it once the new one is in place. A
/// fault is raised writing, naming the path it was writing, and is marked committed once a
/// child has been moved.
///
/// Replacing children rather than the whole area keeps a single-service restore from
/// wiping the other services, and every rename stays on one filesystem, since the staging
/// is inside its target.
fn committed(plan: &[(&str, &Path, PathBuf)]) -> Result<(), Fault> {
    let said = |began: bool, path: &Path| {
        let path = path.to_path_buf();
        move |error: std::io::Error| marked(unwritten(&path)(error), began)
    };
    let mut began = false;
    for (_, target, staging) in plan {
        if !staging.exists() {
            continue;
        }
        for child in fs::read_dir(staging).map_err(said(began, staging))? {
            let child = child.map_err(said(began, staging))?;
            let landed = target.join(child.file_name());
            let aside = aside_of(&landed);
            if landed.symlink_metadata().is_ok() {
                fs::rename(&landed, &aside).map_err(said(began, &landed))?;
                began = true;
            }
            fs::rename(child.path(), &landed).map_err(said(began, &landed))?;
            began = true;
            let _ = remove_any(&aside);
        }
        let _ = fs::remove_dir_all(staging);
    }
    Ok(())
}

/// `fault`, marked committed where something had been moved when it was raised.
fn marked(fault: Fault, began: bool) -> Fault {
    if began {
        fault.once_committed()
    } else {
        fault
    }
}

#[async_trait]
impl Archive for Tar {
    async fn space(&self, dir: &Path, items: &[Item]) -> Result<Space, Fault> {
        let dir = dir.to_path_buf();
        let items = items.to_vec();
        away(move || {
            Ok(Space {
                needed: items.iter().map(weighed).sum(),
                available: free_bytes(&dir),
            })
        })
        .await
    }

    async fn found(&self, items: &[Item]) -> Result<Vec<Found>, Fault> {
        let items = items.to_vec();
        away(move || Ok(looked(&items))).await
    }

    async fn write(
        &self,
        dest: &Path,
        manifest: &Manifest,
        contents: Contents,
        meter: Arc<dyn Meter>,
    ) -> Result<(), Fault> {
        let dest = dest.to_path_buf();
        let manifest = manifest.clone();
        away(move || {
            atomically(&dest, "backup", |builder| {
                let json = serde_json::to_vec(&manifest).map_err(std::io::Error::other)?;
                held(builder, MANIFEST, json.as_slice())?;
                packed(builder, &contents.items, meter.as_ref())?;
                passed(builder, contents.services)
            })
        })
        .await
    }

    async fn write_files(&self, dest: &Path, files: &[(String, String)]) -> Result<(), Fault> {
        let dest = dest.to_path_buf();
        let files = files.to_vec();
        away(move || {
            atomically(&dest, "bundle", |builder| {
                for (name, body) in &files {
                    held(builder, name, body.as_bytes())?;
                }
                Ok(())
            })
        })
        .await
    }

    async fn existing(&self, dir: &Path) -> Result<Vec<Existing>, Fault> {
        let dir = dir.to_path_buf();
        away(move || listed(&dir)).await
    }

    async fn remove(&self, dir: &Path, name: &str) -> Result<(), Fault> {
        let path = dir.join(name);
        away(move || removed(&path)).await
    }
}

#[async_trait]
impl Reader for Tar {
    async fn read_manifest(&self, src: &Path) -> Result<Manifest, Fault> {
        let src = src.to_path_buf();
        away(move || manifest_in(&src)).await
    }

    async fn extract(
        &self,
        src: &Path,
        targets: &[(String, PathBuf)],
        meter: Arc<dyn Meter>,
    ) -> Result<(), Fault> {
        self.extract_when(src, targets, meter, Box::new(|_| Ok(())))
            .await
    }

    async fn extract_when(
        &self,
        src: &Path,
        targets: &[(String, PathBuf)],
        meter: Arc<dyn Meter>,
        ready: Ready,
    ) -> Result<(), Fault> {
        let src = src.to_path_buf();
        let targets = targets.to_vec();
        away(move || extracted(&src, &targets, meter.as_ref(), ready)).await
    }
}

#[cfg(test)]
mod tests;
