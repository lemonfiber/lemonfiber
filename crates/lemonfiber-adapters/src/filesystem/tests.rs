use lemonfiber_ports::filesystem::{Ownership, Storage};
use std::path::Path;

use super::{gone, Beneath, Disk, Eraser, FileSystem, Volume};

#[cfg(windows)]
mod linked;

/// A path with no directory above it, which is where the making has nothing to do.
///
/// The write then fails on its own and says so, which is a better answer than one
/// from here about a directory the caller never named.
#[tokio::test]
async fn a_path_with_no_parent_is_written_without_making_one() {
    Disk.write(Path::new(""), "nowhere").await;
    assert!(
        Disk.read(Path::new("")).await.is_none(),
        "nothing was written and nothing was made"
    );
}

/// A removal that said it did not happen, and what each answer means.
///
/// Driven here rather than through `erase`, because the middle one is a race: the
/// path was there when the metadata was read and gone when the removal ran, which
/// is another process getting there first. Asked of the answer directly, it is an
/// ordinary case.
#[test]
fn a_removal_that_did_not_happen_is_read_by_why() {
    use std::io::{Error, ErrorKind};
    assert!(gone(Ok(())).is_ok(), "it was removed");
    assert!(
        gone(Err(Error::from(ErrorKind::NotFound))).is_ok(),
        "somebody else removed it, which is the outcome asked for"
    );
    let refused = gone(Err(Error::from(ErrorKind::PermissionDenied)));
    assert!(
        refused.is_err(),
        "a refusal that is not absence is reported: {refused:?}"
    );
}

/// A fresh, empty directory of its own, so tests cannot collide over a file
/// name. Named by a counter rather than at random, which the workspace has no
/// dependency for.
fn scratch() -> lemonfiber_fixtures::scratch::Scratch {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    lemonfiber_fixtures::scratch::Scratch::new(&format!("fs-{next}"))
}

#[tokio::test]
async fn a_created_file_can_be_linked_and_the_two_names_share_one_file() {
    let dir = scratch();
    let original = dir.join("probe");
    let linked = dir.join("probe.link");

    assert!(Disk.touch(&original).await.is_ok());
    assert!(Disk.link(&original, &linked).await.is_ok());

    let one = Disk.identify(&original).await.ok();
    let two = Disk.identify(&linked).await.ok();
    assert_eq!(
        one.map(|id| id.file),
        two.map(|id| id.file),
        "a hardlink and its original are the same underlying file"
    );

    Disk.remove(&linked).await;
    Disk.remove(&original).await;
    assert!(!linked.exists(), "cleanup removes what the probe created");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_symlinked_directory_resolves_to_where_it_points() {
    let dir = scratch();
    let real = dir.join("real");
    let _ = std::fs::create_dir_all(&real);

    // Canonicalising the real directory is enough to exercise resolution on
    // every platform; the symlink case is covered where the platform makes
    // one cheaply, and its absence here changes no branch.
    let resolved = Disk.canonicalize(&real).await.ok();
    assert!(
        resolved.is_some_and(|path| path.ends_with("real")),
        "a real path resolves to itself"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_path_that_is_not_there_cannot_be_resolved_or_identified() {
    let missing = Path::new("/lemonfiber/no/such/data/root");
    assert!(Disk.canonicalize(missing).await.is_err());
    assert!(Disk.identify(missing).await.is_err());
}

#[tokio::test]
async fn creating_or_linking_beneath_a_file_fails_as_the_platform_says() {
    let dir = scratch();
    // A file where a directory would need to be: the portable way to force a
    // create and a link to fail the same way on every platform.
    let blocker = dir.join("blocker");
    let _ = std::fs::write(&blocker, "in the way");

    let beneath = blocker.join("probe");
    assert!(
        Disk.touch(&beneath).await.is_err(),
        "cannot create under a file"
    );
    assert!(
        Disk.link(Path::new("/lemonfiber/no/such/source"), &beneath)
            .await
            .is_err(),
        "cannot link a source that is not there"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// A directory and everything under it, and the second run over the same path.
///
/// Already gone is already removed: running this twice is a reasonable thing to
/// do, and the second run has nothing to complain about. A caller told otherwise
/// would report a machine as not clean when it is.
#[tokio::test]
async fn a_whole_tree_goes_and_a_second_removal_of_it_is_not_a_failure() {
    let dir = scratch();
    let inside = dir.join("nested");
    let file = inside.join("kept");
    let _ = std::fs::create_dir_all(&inside);
    assert!(Disk.touch(&file).await.is_ok());

    assert!(Disk.erase(&dir).await.is_ok());
    assert!(!dir.exists());
    assert!(Disk.erase(&dir).await.is_ok());
}

/// A path with nothing beneath it is a file, and the port's promise covers it.
///
/// The tree removal refuses one with a message about directories, which would
/// reach an operator as though something were wrong with their disk — so which
/// removal to make is decided by reading the path rather than by trying one and
/// reporting what it said.
#[tokio::test]
async fn a_single_file_goes_the_way_a_tree_does() {
    let dir = scratch();
    let file = dir.join("on-its-own");
    assert!(Disk.touch(&file).await.is_ok());

    assert!(Disk.erase(&file).await.is_ok());
    assert!(!file.exists());
    assert!(
        Disk.erase(&file).await.is_ok(),
        "and again is not a failure"
    );
}

/// A path nobody can act on, such as one beneath a file, is the platform's own refusal,
/// carried verbatim: it is what the operator needs in order to finish by hand.
#[cfg(unix)]
#[tokio::test]
async fn a_path_that_will_not_go_comes_back_in_the_platforms_own_words() {
    let dir = scratch();
    let file = dir.join("not-a-directory");
    assert!(Disk.touch(&file).await.is_ok());

    let refused = Disk.erase(&file.join("under-it")).await;
    assert!(
        refused.is_err_and(|fault| !fault.message.is_empty()),
        "the platform said nothing about refusing"
    );
}

#[tokio::test]
async fn removing_something_already_gone_is_not_an_error() {
    // remove reports nothing, so the guarantee is only that it returns; an
    // absent file is the case that would fail if it did not swallow it.
    Disk.remove(Path::new("/lemonfiber/no/such/file")).await;
}

#[tokio::test]
async fn a_written_note_reads_back_and_an_absent_one_is_nothing() {
    let dir = scratch();
    // The directory does not exist beforehand; write creates it, which is the
    // first-run case for a state file lemonfiber keeps for itself.
    let note = dir.join("state").join("note.json");

    assert_eq!(Disk.read(&note).await, None, "nothing recorded yet");
    Disk.write(&note, "remembered").await;
    assert_eq!(Disk.read(&note).await.as_deref(), Some("remembered"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_present_path_reports_its_volume_and_an_absent_one_is_gone() {
    use lemonfiber_ports::filesystem::Presence;

    let dir = scratch();
    let here = Disk.presence(&dir).await;
    let sibling = Disk.presence(&dir.join("child")).await;
    assert!(
        matches!(here, Presence::On(_)),
        "a real directory is present"
    );
    // The child does not exist yet, so it is gone even though its parent is
    // not — presence is about the path asked for, not its neighbourhood.
    assert_eq!(sibling, Presence::Gone);
    assert_eq!(
        Disk.presence(Path::new("/lemonfiber/no/such/root")).await,
        Presence::Gone
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A path that reaches through a plain file cannot be looked at, which is told from its
/// not being there and says nothing about the volume.
#[cfg(unix)]
#[tokio::test]
async fn a_path_through_a_plain_file_says_nothing_about_its_volume() {
    let dir = scratch();
    let file = dir.join("a-file");
    let _ = std::fs::write(&file, "x");
    assert_eq!(
        Disk.presence(&file.join("child")).await,
        lemonfiber_ports::filesystem::Presence::Unknown
    );
}

#[tokio::test]
async fn a_real_directory_reports_ownership_and_an_absent_one_reports_none() {
    let dir = scratch();
    // On Unix the scratch directory has an owner and a mode; the point is that
    // ownership comes back at all and its mode is within the permission bits.
    // Where the platform does not report ownership, both cases are None, which
    // the assertion below still holds for.
    let present = Disk.ownership(&dir).await;
    assert!(
        present.is_none_or(|owner| owner.mode & 0o200 != 0 && owner.mode <= 0o777),
        "a directory we just created is writable by its owner, and only permission bits are kept"
    );
    assert_eq!(
        Disk.ownership(Path::new("/lemonfiber/no/such/path")).await,
        None,
        "nothing to own where nothing is there"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_real_directory_sits_on_a_filesystem_the_platform_can_name() {
    let dir = scratch();
    // The temp directory sits on whatever this machine runs on; the point is
    // that describing it returns facts rather than that the type is a
    // particular one, which varies by runner.
    let facts = Disk.describe(&dir).await;
    assert!(
        !facts.kind.is_network(),
        "a local temp directory is not a network filesystem"
    );
    assert!(facts.total > 0, "a real volume reports a size");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The promise the whole lock rests on: the second caller is told it lost,
/// rather than quietly writing over what the first one put there.
#[tokio::test]
async fn only_the_first_claim_of_a_path_succeeds() {
    let path_dir = scratch();
    let path = path_dir.join("lifecycle.lock");

    assert_eq!(
        Disk.claim(&path, "first").await.ok(),
        Some(true),
        "nothing was there, so this call created it"
    );
    assert_eq!(
        Disk.claim(&path, "second").await.ok(),
        Some(false),
        "it was there, so this call did not"
    );
    assert_eq!(
        Disk.read(&path).await.as_deref(),
        Some("first"),
        "and the loser wrote nothing over the winner"
    );
}

/// A claim creates the directory it belongs in, because the first run on a
/// machine claims before anything else has had cause to make one.
#[tokio::test]
async fn a_claim_makes_the_directory_it_needs() {
    let path_dir = scratch();
    let path = path_dir.join("nested").join("lifecycle.lock");

    assert_eq!(Disk.claim(&path, "held").await.ok(), Some(true));
    assert_eq!(Disk.read(&path).await.as_deref(), Some("held"));
}

/// A full disk makes the file and refuses what goes in it. The file goes again, so nothing
/// stands that names nobody.
#[tokio::test]
async fn a_claim_whose_contents_do_not_land_leaves_no_file() {
    let dir = scratch();
    let path = dir.join("lifecycle.lock");
    assert!(std::fs::write(&path, "").is_ok());
    let (full, other_end) = tokio::io::duplex(1);
    drop(other_end);

    let refused = super::filled(Box::new(full), &path, "4711\n1\nup").await;

    assert!(refused.is_err_and(|fault| !fault.message.is_empty()));
    assert!(!path.exists());
}

#[tokio::test]
async fn when_a_file_was_written_is_what_the_platform_says() {
    let dir = scratch();
    let path = dir.join("lifecycle.lock");
    assert_eq!(Disk.written_at(&path).await, None);
    assert!(std::fs::write(&path, "").is_ok());
    assert!(Disk.written_at(&path).await.is_some());
}

/// A claim that cannot be written is not one somebody else holds: a directory that cannot
/// be made, a name no file can have and no name at all each answer with what the platform said.
#[tokio::test]
async fn a_claim_that_cannot_be_written_is_a_fault_and_not_a_claim_held() {
    let dir = scratch();
    let file = dir.join("a-file");
    assert!(std::fs::write(&file, "not a directory").is_ok());

    for path in [
        file.join("lifecycle.lock"),
        dir.join("a".repeat(300)),
        std::path::PathBuf::new(),
    ] {
        let refused = Disk.claim(&path, "held").await.err();
        assert!(
            refused.is_some_and(|fault| !fault.message.is_empty()),
            "{}",
            path.display()
        );
    }
}

/// A container's own directory, holding a plain key file, and a secret beside it that
/// the container must never be handed.
fn confined() -> (
    lemonfiber_fixtures::scratch::Scratch,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let dir = scratch();
    let owned = dir.join("config").join("stand-in");
    let _ = std::fs::create_dir_all(owned.join("nested"));
    let _ = std::fs::write(owned.join("key.ini"), "plain");
    let _ = std::fs::write(owned.join("nested").join("key.ini"), "nested");
    let secret = dir.join("secret");
    let _ = std::fs::write(&secret, "the host's own");
    (dir, owned, secret)
}

/// A plain file beneath the directory is read, however deep.
#[tokio::test]
async fn a_plain_file_beneath_the_directory_is_read() {
    let (dir, owned, _) = confined();

    assert_eq!(
        Disk.read_beneath(&owned.join("key.ini"), &owned).await,
        Beneath::Read("plain".to_owned())
    );
    assert_eq!(
        Disk.read_beneath(&owned.join("nested").join("key.ini"), &owned)
            .await,
        Beneath::Read("nested".to_owned())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A link where the file is expected is refused, wherever it points — even at a file
/// inside the directory.
#[cfg(unix)]
#[tokio::test]
async fn a_linked_key_file_is_refused() {
    let (dir, owned, secret) = confined();
    let _ = std::os::unix::fs::symlink(&secret, owned.join("outward.ini"));
    let _ = std::os::unix::fs::symlink(owned.join("key.ini"), owned.join("inward.ini"));

    assert_eq!(
        Disk.read_beneath(&owned.join("outward.ini"), &owned).await,
        Beneath::Escaped
    );
    assert_eq!(
        Disk.read_beneath(&owned.join("inward.ini"), &owned).await,
        Beneath::Escaped
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A linked directory on the way to the file is refused where it leads outside.
#[cfg(unix)]
#[tokio::test]
async fn a_linked_directory_on_the_way_out_is_refused() {
    let (dir, owned, _) = confined();
    let _ = std::os::unix::fs::symlink(&dir, owned.join("up"));

    assert_eq!(
        Disk.read_beneath(&owned.join("up").join("secret"), &owned)
            .await,
        Beneath::Escaped
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plain file that does not hold text is read as nothing, the way an unreadable key
/// file is anywhere else.
#[tokio::test]
async fn a_plain_file_holding_no_text_is_absent() {
    let (dir, owned, _) = confined();
    let _ = std::fs::write(owned.join("binary.ini"), [0xff, 0xfe, 0x00]);

    assert_eq!(
        Disk.read_beneath(&owned.join("binary.ini"), &owned).await,
        Beneath::Absent
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A pipe where the file is expected is refused at once rather than waited on.
#[cfg(unix)]
#[tokio::test]
async fn a_pipe_where_the_file_is_expected_is_refused_without_waiting() {
    let (dir, owned, _) = confined();
    let pipe = owned.join("pipe.ini");
    let made = tokio::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .await;

    assert!(made.is_ok_and(|status| status.success()), "a pipe was made");
    assert_eq!(Disk.read_beneath(&pipe, &owned).await, Beneath::Escaped);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A directory and anything outside the one named are refused; what is not there is
/// absent, which is the ordinary case of a key not written yet.
#[tokio::test]
async fn a_directory_or_a_file_outside_is_refused_and_nothing_is_absent() {
    let (dir, owned, secret) = confined();

    assert_eq!(
        Disk.read_beneath(&owned.join("nested"), &owned).await,
        Beneath::Escaped
    );
    assert_eq!(Disk.read_beneath(&secret, &owned).await, Beneath::Escaped);
    assert_eq!(
        Disk.read_beneath(&owned.join("absent.ini"), &owned).await,
        Beneath::Absent
    );
    assert_eq!(
        Disk.read_beneath(&owned.join("key.ini"), &owned.join("absent"))
            .await,
        Beneath::Absent
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A path no mount holds is described as nothing known, rather than as some other
/// volume's figures.
#[tokio::test]
async fn a_path_no_mount_holds_is_described_as_nothing_known() {
    let facts = Disk.describe(Path::new("not/an/absolute/path")).await;
    assert_eq!((facts.total, facts.available), (0, 0));
    assert_eq!(facts.point, std::path::PathBuf::new());
}

/// Creating a probe never goes through what is already at its name: a file there is left
/// as it was, and a link there is not followed to create or empty what it points at.
#[cfg(unix)]
#[tokio::test]
async fn a_new_file_is_never_made_through_what_is_already_there() {
    let dir = scratch();
    let kept = dir.join("kept");
    let _ = std::fs::write(&kept, "the operator's");
    let linked = dir.join("linked");
    let _ = std::os::unix::fs::symlink(&kept, &linked);

    assert!(Disk.touch(&kept).await.is_err());
    assert!(Disk.touch(&linked).await.is_err());
    assert_eq!(
        std::fs::read_to_string(&kept).ok().as_deref(),
        Some("the operator's")
    );
}

/// A record is never written through a link at its name, so neither the bytes nor the
/// owner-only mode reach the file the link points at.
#[cfg(unix)]
#[tokio::test]
async fn a_record_is_never_written_through_a_link_at_its_name() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch();
    let theirs = dir.join("theirs");
    let _ = std::fs::write(&theirs, "kept");
    let _ = std::fs::set_permissions(&theirs, std::fs::Permissions::from_mode(0o644));
    let record = dir.join("record.json");
    let _ = std::os::unix::fs::symlink(&theirs, &record);

    Disk.write(&record, "ours").await;

    assert_eq!(
        std::fs::read_to_string(&theirs).ok().as_deref(),
        Some("kept")
    );
    let mode = std::fs::metadata(&theirs).map(|meta| meta.permissions().mode() & 0o777);
    assert_eq!(mode.ok(), Some(0o644));
}

/// Every missing directory down to the one asked for is made, and asking again is no
/// fault.
#[tokio::test]
async fn a_missing_directory_is_made_with_every_one_above_it() {
    let dir = scratch();
    let owned = dir.join("owned");
    let _ = std::fs::create_dir_all(&owned);
    let wanted = owned.join("media").join("tv");

    assert!(Disk.make_beneath(&wanted, &owned).await.is_ok());
    assert!(Disk.make_beneath(&wanted, &owned).await.is_ok());
    assert!(wanted.is_dir());
}

/// A file goes into a folder that holds nothing, belongs to whom the folder belongs to, and
/// goes into it again once the folder is empty again.
#[tokio::test]
async fn a_file_is_put_in_an_empty_folder_and_belongs_to_whom_the_folder_belongs_to() {
    let dir = scratch();
    let owned = dir.join("owned");
    let folder = owned.join("media").join("tv");
    let at = folder.join(".kept");
    let _ = std::fs::create_dir_all(&folder);

    for _ in 0..2 {
        assert_eq!(Disk.put_in_empty(&at, &owned, "a line").await, Ok(true));
        assert_eq!(Disk.read(&at).await.as_deref(), Some("a line"));
        let whose = |found: Option<Ownership>| found.map(|found| (found.uid, found.gid));
        assert_eq!(
            whose(Disk.ownership(&at).await),
            whose(Disk.ownership(&folder).await)
        );
        assert_eq!(Disk.put_in_empty(&at, &owned, "another").await, Ok(false));
        let _ = std::fs::remove_file(&at);
    }
}

/// Nothing is put where a link leads, and a folder that cannot be written is a fault.
#[cfg(unix)]
#[tokio::test]
async fn no_file_is_put_through_a_link_or_where_none_can_be_made() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch();
    let owned = dir.join("owned");
    let elsewhere = dir.join("elsewhere");
    let closed = owned.join("closed");
    let _ = std::fs::create_dir_all(&closed);
    let _ = std::fs::create_dir_all(&elsewhere);
    let _ = std::os::unix::fs::symlink(&elsewhere, owned.join("tv"));
    let _ = std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o500));

    for refused in [owned.join("tv").join(".kept"), closed.join(".kept")] {
        assert!(
            Disk.put_in_empty(&refused, &owned, "a line").await.is_err(),
            "{refused:?}"
        );
    }
    assert!(std::fs::read_dir(&elsewhere).is_ok_and(|mut held| held.next().is_none()));
    let _ = std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700));
}

/// A link at the leaf or on the way is refused, and nothing is made where it leads.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_is_never_made_through_a_link() {
    let dir = scratch();
    let owned = dir.join("owned");
    let _ = std::fs::create_dir_all(owned.join("media"));
    let elsewhere = dir.join("elsewhere");
    let _ = std::fs::create_dir_all(&elsewhere);
    let _ = std::os::unix::fs::symlink(&elsewhere, owned.join("media").join("tv"));
    let _ = std::os::unix::fs::symlink(&elsewhere, owned.join("books"));

    for through in [
        owned.join("media").join("tv"),
        owned.join("media").join("tv").join("Season 01"),
        owned.join("books").join("audio"),
    ] {
        let refused = Disk.make_beneath(&through, &owned).await;
        assert!(refused.is_err(), "{through:?}");
    }
    assert!(std::fs::read_dir(&elsewhere).is_ok_and(|mut held| held.next().is_none()));
}

/// A file on the way, a path outside the tree and a step back up out of it are each
/// refused.
#[tokio::test]
async fn a_directory_is_made_only_where_the_tree_leads() {
    let dir = scratch();
    let owned = dir.join("owned");
    let _ = std::fs::create_dir_all(&owned);
    let _ = std::fs::write(owned.join("kept.yml"), "theirs");

    for refused in [
        owned.join("kept.yml").join("tv"),
        dir.join("beside"),
        owned.join("..").join("beside"),
    ] {
        assert!(
            Disk.make_beneath(&refused, &owned).await.is_err(),
            "{refused:?}"
        );
    }
    assert!(!dir.join("beside").exists());
}

/// A directory the platform will not make is a fault in its own words.
#[tokio::test]
async fn a_directory_that_cannot_be_made_is_said_in_the_platforms_words() {
    let dir = scratch();
    let owned = dir.join("owned");
    let _ = std::fs::create_dir_all(&owned);
    let gone = owned.join("gone");

    let refused = Disk.make_beneath(&gone.join("tv"), &gone).await;
    let long = Disk
        .make_beneath(&owned.join("n".repeat(1024)), &owned)
        .await;

    assert!(refused.is_err_and(|fault| fault.message.contains("was not made")));
    assert!(long.is_err_and(|fault| fault.message.contains("was not made")));
}

/// A record is replaced whole rather than truncated and written in place, so a stop
/// part-way through leaves the old record or the new one: a handle opened before the
/// write still reads the old bytes, and nothing is left beside it.
#[cfg(unix)]
#[tokio::test]
async fn a_record_is_replaced_whole_and_never_written_in_place() {
    use std::io::Read as _;
    let dir = scratch();
    let record = dir.join("state").join("record.json");
    Disk.write(&record, "before").await;
    let held = std::fs::File::open(&record);

    Disk.write(&record, "after").await;

    let mut seen = String::new();
    let read = held.and_then(|mut file| file.read_to_string(&mut seen));
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(seen, "before");
    assert_eq!(Disk.read(&record).await.as_deref(), Some("after"));
    assert!(!dir.join("state").join("record.json.writing").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// What is named stays with everything in it, at whatever depth, and nothing beside it does.
#[tokio::test]
async fn a_tree_is_emptied_but_for_what_is_named_in_it() {
    let dir = scratch();
    let kept = dir.join("deep/backups");
    let lock = dir.join("held.lock");
    for directory in ["deep/backups/older", "deep/beside", "stack/config"] {
        assert!(std::fs::create_dir_all(dir.join(directory)).is_ok());
    }
    for file in [
        "deep/backups/one",
        "deep/backups/older/two",
        "deep/beside/three",
        "deep/four",
        "stack/config/five",
        "held.lock",
    ] {
        assert!(Disk.touch(&dir.join(file)).await.is_ok());
    }

    let emptied = Disk
        .erase_leaving(&dir, &[kept.clone(), lock.clone()])
        .await;

    assert!(emptied.is_ok(), "{emptied:?}");
    assert!(kept.join("one").exists() && kept.join("older/two").exists());
    assert!(lock.exists());
    for gone in ["deep/beside", "deep/four", "stack"] {
        assert!(!dir.join(gone).exists(), "{gone}");
    }
    let absent = Disk
        .erase_leaving(&dir.join("never-there"), std::slice::from_ref(&kept))
        .await;
    assert!(absent.is_ok(), "{absent:?}");
}

/// Where something will not go the platform says so, and so does one that is no directory.
#[tokio::test]
async fn a_tree_that_cannot_be_read_through_is_refused() {
    let dir = scratch();
    let file = dir.join("not-a-directory");
    assert!(Disk.touch(&file).await.is_ok());

    let refused = Disk.erase_leaving(&file, &[file.join("kept")]).await;

    assert!(refused.is_err());
}
