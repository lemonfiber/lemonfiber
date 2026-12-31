//! What a capture by root comes to where something it copies leads elsewhere.

use std::os::unix::fs::{lchown, symlink, MetadataExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use lemonfiber_core::archive::{Archive, Fault};
use lemonfiber_core::backup::{self, Grounds, Item, Manifest, Scope};
use lemonfiber_core::copying::Meter;
use lemonfiber_fixtures::ports::STAMPED;

use super::{holding::entries, install, scratch, unmetered, write_file};
use crate::archive::Tar;

/// The user and group the stack belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// `at` and all beneath it, no link followed, given to the operator where root runs this;
/// whether root does.
fn given(at: &Path) -> bool {
    let as_root = std::fs::symlink_metadata(at).is_ok_and(|found| found.uid() == 0);
    if as_root {
        assert!(lchown(at, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
        let beneath = std::fs::symlink_metadata(at).is_ok_and(|found| found.is_dir());
        for entry in std::fs::read_dir(at)
            .ok()
            .filter(|_| beneath)
            .into_iter()
            .flatten()
            .flatten()
        {
            given(&entry.path());
        }
    }
    as_root
}

/// The service directory `source` captured into `dest`, told to `meter`.
async fn captured(
    root: &Path,
    source: PathBuf,
    dest: &Path,
    meter: Arc<dyn Meter>,
) -> Result<(), Fault> {
    capturing(root, (source, &[""]), dest, meter).await
}

/// `source`, in which services keep their own files beneath each of `own`, captured into `dest`,
/// told to `meter`.
async fn capturing(
    root: &Path,
    (source, own): (PathBuf, &[&str]),
    dest: &Path,
    meter: Arc<dyn Meter>,
) -> Result<(), Fault> {
    let paths = install(root);
    let plan = backup::plan(&Grounds::carried(&paths), &Scope::WholeStack, &[]);
    let manifest = Manifest::describe(&plan, "0.3.0", STAMPED, "/srv/media");
    let item = Item {
        source,
        archive_path: "services/sonarr".to_owned(),
        label: "sonarr configuration".to_owned(),
        left_out: Vec::new(),
        of_services: own.iter().map(PathBuf::from).collect(),
    };
    Tar.write(dest, &manifest, &[item], meter).await
}

/// Run by root, a service's directory the operator made a link to one of root's is refused with
/// no archive left, and one that leads to a directory of the operator's own is packed.
#[tokio::test]
async fn a_capture_by_root_follows_a_link_only_to_what_is_the_operators() {
    let root = scratch("led-source");
    let real = std::fs::create_dir_all(&*root)
        .and_then(|()| std::fs::canonicalize(&*root))
        .unwrap_or_default();
    write_file(&real.join("roots/secret"), "not the operator's");
    write_file(&real.join("home/moved/config.xml"), "<Config/>");
    assert!(std::fs::create_dir_all(real.join("home/config")).is_ok());
    for (to, name) in [("roots", "sonarr"), ("home/moved", "radarr")] {
        assert!(symlink(real.join(to), real.join("home/config").join(name)).is_ok());
    }
    let as_root = given(&real.join("home"));
    let (led, own) = (real.join("led.tar.gz"), real.join("own.tar.gz"));

    let refused = captured(&real, real.join("home/config/sonarr"), &led, unmetered()).await;
    let packed = captured(&real, real.join("home/config/radarr"), &own, unmetered()).await;

    assert_eq!(refused.is_ok(), !as_root, "{refused:?}");
    assert_eq!(led.exists(), !as_root);
    assert!(packed.is_ok(), "{packed:?}");
    assert!(entries(&own).contains(&"services/sonarr/config.xml".to_owned()));
}

/// What a copy told of root's: how many files it took, and each it left out.
#[derive(Default)]
struct Told {
    taken: AtomicUsize,
    left_out: Mutex<Vec<PathBuf>>,
}

impl Told {
    /// How many files of root's were taken, and what was left out.
    fn said(&self) -> (usize, Vec<PathBuf>) {
        let left_out = self.left_out.lock().map(|held| held.clone());
        (
            self.taken.load(Ordering::SeqCst),
            left_out.unwrap_or_default(),
        )
    }
}

impl Meter for Told {
    fn whole(&self, _bytes: u64) {}

    fn writing(&self, _entry: &str) {}

    fn wrote(&self, _bytes: u64) {}

    fn took_roots(&self) {
        self.taken.fetch_add(1, Ordering::SeqCst);
    }

    fn left_out(&self, at: &Path) {
        let _ = self
            .left_out
            .lock()
            .map(|mut held| held.push(at.to_path_buf()));
    }
}

/// Run by root, a second name the operator gave a file of root's in a service's directory stays
/// out and is told, with the rest packed, and one they gave a file of their own is packed.
#[tokio::test]
async fn a_capture_by_root_packs_no_second_name_of_a_file_of_roots() {
    let root = scratch("led-hard");
    write_file(&root.join("secret"), "not the operator's");
    write_file(&root.join("theirs/config.xml"), "<Config/>");
    let again = root.join("theirs/again.xml");
    assert!(std::fs::hard_link(root.join("theirs/config.xml"), &again).is_ok());
    let as_root = given(&root.join("theirs"));
    let second = root.join("theirs/second");
    assert!(std::fs::hard_link(root.join("secret"), &second).is_ok());
    let (dest, told) = (root.join("led.tar.gz"), Arc::new(Told::default()));

    let made = captured(&root, root.join("theirs"), &dest, told.clone()).await;

    assert!(made.is_ok(), "{made:?}");
    let held = entries(&dest);
    let holds = |name: &str| held.contains(&format!("services/sonarr/{name}"));
    assert!(holds("config.xml") && holds("again.xml"), "{held:?}");
    assert_eq!(holds("second"), !as_root, "{held:?}");
    let left_out = if as_root { vec![second] } else { Vec::new() };
    assert_eq!(told.said(), (0, left_out));
}

/// Run by root, a file of root's is packed out of the directories services keep their own files
/// in, as Audiobookshelf leaves one there, and counted; anywhere else beneath the operator's it
/// is refused with no archive left.
#[tokio::test]
async fn a_capture_by_root_takes_files_of_roots_from_the_services_directories_alone() {
    let root = scratch("led-roots");
    write_file(&root.join("stack/compose.yml"), "services: {}");
    let service = root.join("stack/mounts/audiobookshelf");
    write_file(&service.join("theirs"), "theirs");
    let as_root = given(&root.join("stack"));
    write_file(&service.join("absdatabase.sqlite"), "a service's");
    let (own, other) = (root.join("own.tar.gz"), root.join("other.tar.gz"));
    let told = Arc::new(Told::default());
    let source = || root.join("stack");

    let made = capturing(&root, (source(), &["mounts"]), &own, told.clone()).await;
    write_file(&root.join("stack/left"), "not lemonfiber's");
    let refused = capturing(&root, (source(), &["mounts"]), &other, unmetered()).await;

    assert!(made.is_ok(), "{made:?}");
    assert_eq!(told.said(), (usize::from(as_root), Vec::new()));
    let held = entries(&own);
    assert!(
        held.iter()
            .any(|name| name.ends_with("audiobookshelf/absdatabase.sqlite")),
        "{held:?}"
    );
    assert_eq!(refused.is_err(), as_root, "{refused:?}");
    assert_eq!(other.exists(), !as_root);
}

/// A meter that puts a link in place of a directory or a file the moment the capture says it is
/// at `named`.
struct Swapping {
    /// What the capture calls what it is at then.
    named: &'static str,
    /// What the link takes the place of.
    at: PathBuf,
    /// What the link in its place leads to.
    to: PathBuf,
}

impl Meter for Swapping {
    fn whole(&self, _bytes: u64) {}

    fn writing(&self, entry: &str) {
        if entry == self.named {
            let aside = self.at.with_file_name("zz-aside");
            assert!(std::fs::rename(&self.at, aside).is_ok());
            assert!(symlink(&self.to, &self.at).is_ok());
        }
    }

    fn wrote(&self, _bytes: u64) {}
}

/// A directory taken away and replaced by a link while the capture walks leads the walk
/// nowhere, whoever runs it.
#[tokio::test]
async fn a_directory_swapped_for_a_link_during_the_walk_leads_nowhere() {
    let root = scratch("led-swapped");
    write_file(&root.join("roots/secret"), "not the operator's");
    write_file(&root.join("theirs/deep/file"), "<Config/>");
    given(&root.join("theirs"));
    let dest = root.join("swapped.tar.gz");
    let swapping = Arc::new(Swapping {
        named: "services/sonarr/deep",
        at: root.join("theirs/deep"),
        to: root.join("roots"),
    });

    let written = captured(&root, root.join("theirs"), &dest, swapping).await;

    assert!(root.join("theirs/deep").is_symlink());
    let packed = written.map(|()| entries(&dest)).unwrap_or_default();
    let secret = packed.iter().any(|name| name.ends_with("secret"));
    assert!(!secret, "what the link leads to was packed: {packed:?}");
}

/// A file taken away and replaced by a link between the listing of its directory and its turn is
/// not packed, nor is what the link leads to: the capture ends with no archive left.
#[tokio::test]
async fn a_file_swapped_for_a_link_during_the_walk_leads_nowhere() {
    let root = scratch("led-swapped-file");
    write_file(&root.join("roots/secret"), "not the operator's");
    write_file(&root.join("theirs/a"), "first");
    write_file(&root.join("theirs/b"), "second");
    given(&root.join("theirs"));
    let dest = root.join("swapped.tar.gz");
    let swapping = Arc::new(Swapping {
        named: "services/sonarr/a",
        at: root.join("theirs/b"),
        to: root.join("roots/secret"),
    });

    let written = captured(&root, root.join("theirs"), &dest, swapping).await;

    assert!(root.join("theirs/b").is_symlink());
    assert!(written.is_err(), "{written:?}");
    assert!(!dest.exists());
}
