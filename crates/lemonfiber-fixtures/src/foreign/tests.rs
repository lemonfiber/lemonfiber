use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_ports::filesystem::{Beneath, Confined, Fault, Lying, Readable};

use super::Foreign;

/// A disk that answers every call with a fault naming the call, so what a disk over it
/// answers shows which call reached it.
struct Naming;

impl Confined for Naming {
    fn read(&self, _: &Path, _: &Path) -> Beneath {
        Beneath::Read("read".to_owned())
    }

    fn overwrite(&self, _: &Path, _: &Path, _: &[u8]) -> Result<(), Fault> {
        Err(Fault::new("overwrite"))
    }

    fn written(&self, _: &Path, _: &Path, _: &[u8], _: Readable) -> Result<(), Fault> {
        Err(Fault::new("written"))
    }

    fn lies(&self, _: &Path, _: &Path) -> Lying {
        Lying::Escaped
    }

    fn moved(&self, _: &Path, _: &Path, _: &Path) -> Result<(), Fault> {
        Err(Fault::new("moved"))
    }

    fn made(&self, _: &Path, _: &Path, _: Readable) -> Result<(), Fault> {
        Err(Fault::new("made"))
    }

    fn replaced(&self, _: &Path, _: &Path, _: &[u8], _: Readable) -> Result<(), Fault> {
        Err(Fault::new("replaced"))
    }

    fn bytes(&self, _: &Path, _: &Path) -> Result<Option<Vec<u8>>, Fault> {
        Err(Fault::new("bytes"))
    }

    fn removed(&self, _: &Path, _: &Path) -> Result<(), Fault> {
        Err(Fault::new("removed"))
    }

    fn rooted(&self, _: &Path, _: &Path, _: &Path) -> bool {
        true
    }

    fn handed(&self, _: &Path, _: &Path, _: &Path, _: (u32, u32)) -> Result<(), Fault> {
        Err(Fault::new("handed"))
    }
}

/// A disk over [`Naming`] on which `/stack/held` is another user's.
fn disk() -> Arc<Foreign> {
    Foreign::holding(Arc::new(Naming), PathBuf::from("/stack/held"))
}

/// The message of `answered`'s fault, or none where it answered `Ok`.
fn said<T>(answered: Result<T, Fault>) -> Option<String> {
    answered.err().map(|fault| fault.message)
}

#[test]
fn making_the_held_directory_is_refused_in_every_mode() {
    let disk = disk();
    let (held, within) = (Path::new("/stack/held"), Path::new("/stack"));

    for readable in [Readable::Owner, Readable::Private, Readable::Shared] {
        assert_eq!(
            said(disk.made(held, within, readable)),
            Some("it is somebody else's".to_owned())
        );
    }
}

#[test]
fn every_other_call_is_the_disk_beneath() {
    let disk = disk();
    let (path, within) = (Path::new("/stack/other"), Path::new("/stack"));

    assert!(matches!(disk.read(path, within), Beneath::Read(read) if read == "read"));
    assert_eq!(disk.lies(path, within), Lying::Escaped);
    assert!(disk.rooted(path, within, path));
    let answers = [
        said(disk.overwrite(path, within, b"")),
        said(disk.written(path, within, b"", Readable::Shared)),
        said(disk.moved(path, path, within)),
        said(disk.made(path, within, Readable::Owner)),
        said(disk.replaced(path, within, b"", Readable::Shared)),
        said(disk.bytes(path, within)),
        said(disk.removed(path, within)),
        said(disk.handed(path, within, path, (1000, 1000))),
    ];
    assert_eq!(
        answers,
        [
            "overwrite",
            "written",
            "moved",
            "made",
            "replaced",
            "bytes",
            "removed",
            "handed"
        ]
        .map(|call| Some(call.to_owned()))
    );
}
