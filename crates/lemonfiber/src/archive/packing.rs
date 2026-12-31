//! What a capture packs, gone through by the handle of each directory.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::write::GzEncoder;
use lemonfiber_core::copying::Meter;
use lemonfiber_platform::beneath::{Kind, Taken, Tree};

/// How one item is gone through: what is left out of it, what in it services keep their own files
/// in, each by where it is on this machine, and what the copy is told to.
pub(super) struct Walk<'a> {
    pub(super) left_out: Vec<PathBuf>,
    pub(super) of_services: Vec<PathBuf>,
    pub(super) meter: &'a dyn Meter,
}

impl Walk<'_> {
    /// The file `name` of `tree`, open to be read; nothing where it stays out.
    fn file(&self, tree: &Tree, name: &OsStr) -> std::io::Result<Option<File>> {
        let at = tree.at().join(name);
        if !self.of_services.iter().any(|own| at.starts_with(own)) {
            return tree.file(name).map(Some);
        }
        match tree.taken(name)? {
            Taken::File { file, roots } => {
                if roots {
                    self.meter.took_roots();
                }
                Ok(Some(file))
            }
            Taken::Another => {
                self.meter.left_out(&at);
                Ok(None)
            }
        }
    }
}

/// A directory and everything beneath it that is a directory or a file, in name order,
/// apart from what `walk` leaves out.
///
/// Written out rather than handed to `append_dir_all`, which follows a link to what it
/// points at, and gone through by the handle of each directory, so that one swapped for a link
/// meanwhile is not gone into. A link is left out altogether rather than kept as a link: a
/// restore refuses one, and a link is not something lemonfiber wrote. So is anything that is
/// neither a file nor a directory, which no service keeps its configuration in.
///
/// Root packs its own files only where services keep theirs: one of root's anywhere else, in a
/// directory of somebody else's, is refused.
pub(super) fn walked(
    builder: &mut tar::Builder<GzEncoder<File>>,
    name: &Path,
    tree: &Tree,
    walk: &Walk<'_>,
) -> std::io::Result<()> {
    walk.meter.writing(&name.to_string_lossy());
    let mut header = tar::Header::new_gnu();
    header.set_metadata_in_mode(&tree.metadata()?, tar::HeaderMode::Complete);
    builder.append_data(&mut header, name, std::io::empty())?;
    for inside in tree.entries()? {
        if walk.left_out.contains(&tree.at().join(&inside.name)) {
            continue;
        }
        let at = name.join(&inside.name);
        match inside.kind {
            Kind::Directory => walked(builder, &at, &tree.directory(&inside.name)?, walk)?,
            Kind::File => {
                if let Some(file) = walk.file(tree, &inside.name)? {
                    file_metered(builder, file, &at, walk.meter)?;
                }
            }
            Kind::Link | Kind::Other => {}
        }
    }
    Ok(())
}

/// One open `file`, appended as `at` with its bytes told to `meter` as they are read.
pub(super) fn file_metered(
    builder: &mut tar::Builder<GzEncoder<File>>,
    file: File,
    at: &Path,
    meter: &dyn Meter,
) -> std::io::Result<()> {
    meter.writing(&at.to_string_lossy());
    let mut header = tar::Header::new_gnu();
    header.set_metadata_in_mode(&file.metadata()?, tar::HeaderMode::Complete);
    builder.append_data(&mut header, at, Metered { inner: file, meter })
}

/// A reader whose bytes are told to a [`Meter`] as they are read.
pub(super) struct Metered<'meter, R> {
    pub(super) inner: R,
    pub(super) meter: &'meter dyn Meter,
}

impl<R: Read> Read for Metered<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.meter.wrote(u64::try_from(read).unwrap_or(u64::MAX));
        Ok(read)
    }
}
