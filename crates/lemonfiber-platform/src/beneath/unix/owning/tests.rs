use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use rustix::fd::AsFd as _;
use rustix::fs::{lstat, Stat};

use super::super::super::{created, handed, made, make, replaced, rooted, Kept, Refusal};
use super::{
    goes_to, hand, handable, handed_by, handing, heir, kept_from_others, own, passed_on,
    roots_alone, unopened,
};
use crate::scratch::Scratch;

/// A service's user and group.
const SERVICE: (u32, u32) = (1000, 1001);

/// The variable that says these tests are to be run by root.
const BY_ROOT: &str = "LEMONFIBER_TESTED_BY_ROOT";

/// `at` as the platform reads it, as though `uid` and `gid` owned it.
fn owned_by(at: &Path, (uid, gid): (u32, u32)) -> Option<Stat> {
    lstat(at).ok().map(|mut found| {
        found.st_uid = uid;
        found.st_gid = gid;
        found
    })
}

/// A stack directory holding a service's own directory with a file in it, and a file of
/// the operator's outside the stack.
fn stack() -> (Scratch, PathBuf, PathBuf) {
    let dir = Scratch::new("owning");
    let root = dir.path().join("stack");
    let _ = std::fs::create_dir_all(root.join("config/service"));
    let _ = std::fs::write(root.join("config/service/kept"), "kept");
    let outside = dir.path().join("outside");
    let _ = std::fs::write(&outside, "theirs");
    (dir, root, outside)
}

/// Who owns `at`, no link followed.
fn owner(at: &Path) -> Option<(u32, u32)> {
    std::fs::symlink_metadata(at)
        .ok()
        .map(|found| (found.uid(), found.gid()))
}

#[test]
fn what_root_makes_in_a_directory_of_somebody_elses_goes_to_them_and_nothing_else_does() {
    let (dir, root, _) = stack();
    let (service, file) = (
        root.join("config/service"),
        root.join("config/service/kept"),
    );
    let link = dir.path().join("link");
    assert!(symlink(&file, &link).is_ok());
    let theirs = owned_by(&service, SERVICE);
    let roots = owned_by(&service, (0, 0));
    assert!(theirs.is_some() && roots.is_some());

    let goes = |held: &Path, whose, directory: &Option<Stat>| {
        owned_by(held, whose)
            .zip(*directory)
            .and_then(|(held, directory)| heir(&held, &directory))
    };

    assert_eq!(goes(&file, (0, 0), &theirs), Some(SERVICE));
    assert_eq!(goes(&service, (0, 0), &theirs), Some(SERVICE));
    assert_eq!(goes(&file, (0, 0), &roots), None);
    assert_eq!(goes(&file, (1002, 1002), &theirs), None);
    assert_eq!(goes(&link, (0, 0), &theirs), None);
}

#[test]
fn a_file_another_name_leads_to_is_not_handed_over() {
    let (dir, root, _) = stack();
    let file = root.join("config/service/kept");
    let alone = owned_by(&file, (0, 0));
    assert!(alone.is_some_and(|found| handable(&found)));

    assert!(std::fs::hard_link(&file, dir.path().join("another")).is_ok());

    let named_twice = owned_by(&file, (0, 0));
    assert!(named_twice.is_some_and(|found| !handable(&found)));
    assert!(matches!(handing(&file, &root), Ok(None)));
}

#[test]
fn a_link_at_the_name_or_on_the_way_is_refused_and_not_handed_over() {
    let (dir, root, outside) = stack();
    let link = root.join("config/service/link");
    assert!(symlink(&outside, &link).is_ok());
    let beyond = dir.path().join("beyond");
    assert!(std::fs::create_dir_all(beyond.join("deeper")).is_ok());
    let way = root.join("config/way");
    assert!(symlink(&beyond, &way).is_ok());

    assert!(matches!(handing(&link, &root), Err(Refusal::Escaped)));
    assert!(matches!(
        handing(&way.join("deeper"), &root),
        Err(Refusal::Said(why)) if why.contains("a link")
    ));
    assert!(matches!(
        handing(Path::new("/"), &root),
        Err(Refusal::Escaped)
    ));
    assert!(!rooted(&link, &root, &root));
}

#[test]
fn what_is_handed_over_is_what_was_opened_and_a_refusal_names_it() {
    let (_dir, root, _) = stack();
    let service = root.join("config/service");
    let us = owner(&service).unwrap_or_default();
    let opened = std::fs::File::open(&service).map(rustix::fd::OwnedFd::from);
    assert!(opened.is_ok());
    let Ok(opened) = opened else {
        return;
    };

    assert_eq!(goes_to(&opened, &opened), Ok(None));
    assert_eq!(passed_on(opened.as_fd(), None), Ok(()));
    assert_eq!(passed_on(opened.as_fd(), Some(us)), Ok(()));
    crate::fs::settled::settle_root(&service);
    assert_eq!(hand(&service, &opened, us), Ok(()));
    assert_eq!(owner(&service), Some(us));

    let refused = hand(&service, &opened, (0, 0));
    if us.0 == 0 {
        assert_eq!(refused, Ok(()));
    } else {
        assert!(
            matches!(&refused, Err(Refusal::Said(why)) if why.contains("was not handed to 0:0")),
            "{refused:?}"
        );
    }
}

/// A directory of root's that anybody may open is root's to hand over and nobody else's.
#[test]
fn what_is_roots_is_opened_and_only_root_hands_it_over() {
    let (_dir, root, _) = stack();
    let service = root.join("config/service");
    let as_root = owner(&service).is_some_and(|(uid, _)| uid == 0);
    let (usr, top) = (Path::new("/usr"), Path::new("/"));
    assert!(matches!(handing(usr, top), Ok(Some(_))));

    let (path, within) = if as_root {
        (service.as_path(), root.as_path())
    } else {
        (usr, top)
    };
    assert_eq!(handed_by(false, (path, within, within), SERVICE), Ok(()));
    let handed = handed_by(true, (path, within, path), SERVICE);
    if as_root {
        assert_eq!(handed, Ok(()));
        assert_eq!(owner(path), Some(SERVICE));
    } else {
        assert!(
            matches!(&handed, Err(Refusal::Said(why)) if why.contains("was not handed to 1000:1001")),
            "{handed:?}"
        );
    }
}

#[test]
fn what_cannot_be_opened_says_why_and_a_link_is_an_escape() {
    let (_dir, root, _) = stack();
    let unnamed = handing(&root.join("n".repeat(300)), &root);
    assert!(matches!(&unnamed, Err(Refusal::Said(why)) if why.contains("was not opened")));
    assert_eq!(unopened(&root, rustix::io::Errno::LOOP), Refusal::Escaped);

    let as_root = owner(&root).is_some_and(|(uid, _)| uid == 0);
    for shut in ["/root", "/private/var/root"].map(Path::new) {
        if !as_root && owner(shut).is_some() {
            let refused = handing(shut, Path::new("/"));
            assert!(matches!(&refused, Err(Refusal::Said(why)) if why.contains("was not opened")));
        }
    }
}

#[test]
fn what_is_not_there_is_not_handed_over() {
    let (_dir, root, _) = stack();

    assert!(matches!(
        handing(&root.join("config/service/none"), &root),
        Ok(None)
    ));
    assert!(matches!(
        handing(&root.join("config/none/none"), &root),
        Ok(None)
    ));
    assert_eq!(
        handed(&root.join("config/service/none"), &root, &root, SERVICE),
        Ok(())
    );
}

#[test]
fn a_directory_is_the_writers_own_where_it_is_theirs_or_root_writes_beneath_its_owners() {
    assert!(own(1000, 1000, 1000));
    assert!(own(0, 0, 1000));
    assert!(own(1000, 0, 1000));
    assert!(!own(1000, 0, 0));
    assert!(!own(1002, 0, 1000));
    assert!(!own(1000, 1002, 1000));
}

/// Run by root, hands a service's directory over and writes into it as each writer does;
/// run by anybody else, hands nothing over and leaves everything the writer's.
#[test]
fn a_directory_handed_to_a_service_and_all_written_into_it_after_are_the_services() {
    let (_dir, root, outside) = stack();
    let us = owner(&root);
    let as_root = us.is_some_and(|(uid, _)| uid == 0);
    assert!(
        as_root || std::env::var_os(BY_ROOT).is_none(),
        "{BY_ROOT} says root runs this, and root does not"
    );
    let service = root.join("config/service");
    let link = service.join("planted");
    assert!(symlink(&outside, &link).is_ok());
    assert_eq!(rooted(&service, &root, &root), as_root);

    assert_eq!(handed(&service, &root, &root, SERVICE), Ok(()));

    let theirs = if as_root { Some(SERVICE) } else { us };
    assert_eq!(owner(&service), theirs);
    assert!(!rooted(&service, &root, &root));
    assert_eq!(owner(&service.join("kept")), us, "what is in it is left");
    assert_eq!(made(&service.join("one"), &root, Kept::SHARED), Ok(()));
    assert_eq!(make(&service.join("two/three"), &root), Ok(()));
    assert!(created(&service.join("new/file"), &root, 0o600).is_ok());
    for kept in [Kept::OWNER, Kept::PRIVATE] {
        let secret = service.join(format!("keys/{}", kept.owned));
        assert_eq!(replaced(&secret, &service, b"secret", kept), Ok(()));
        assert!(std::fs::metadata(&secret)
            .is_ok_and(|found| found.permissions().mode() & 0o777 == 0o600));
    }
    for beneath in [
        "one",
        "two",
        "two/three",
        "new",
        "new/file",
        "keys",
        "keys/true",
        "keys/false",
    ] {
        assert_eq!(owner(&service.join(beneath)), theirs, "{beneath}");
    }

    assert!(matches!(
        created(&link, &root, 0o600),
        Err(Refusal::Escaped)
    ));
    assert_eq!(replaced(&link, &root, b"ours", Kept::PRIVATE), Ok(()));
    assert_eq!(owner(&outside), us);
    assert_eq!(
        std::fs::read_to_string(&outside).ok().as_deref(),
        Some("theirs"),
        "a link leads no write outside"
    );
    assert_eq!(owner(&root.join("config")), us);
}

/// Run by root, what a record of the operator's names stays root's, whoever may read it there,
/// and what this run made or a record of root's names is given.
#[test]
fn root_gives_nothing_away_on_the_word_of_a_record_somebody_else_can_change() {
    let (dir, root, _) = stack();
    if owner(&root).is_none_or(|(uid, _)| uid != 0) {
        return;
    }
    let chowned =
        |at: &Path| std::os::unix::fs::chown(at, Some(SERVICE.0), Some(SERVICE.1)).is_ok();
    let theirs = dir.path().join("theirs");
    assert!(std::fs::create_dir(&theirs).is_ok());
    let (planted, among) = (theirs.join("journal"), theirs.join("roots-journal"));
    let (open, roots) = (dir.path().join("open"), dir.path().join("journal"));
    for record in [&planted, &among, &open, &roots] {
        assert!(std::fs::write(record, "names it").is_ok());
    }
    assert!(chowned(&theirs) && chowned(&planted));
    let everybodys = std::fs::Permissions::from_mode(0o666);
    assert!(std::fs::set_permissions(&open, everybodys).is_ok());
    let service = root.join("config/service");

    for record in [&planted, &among, &open] {
        assert!(!rooted(&service, &root, record), "{record:?}");
        assert_eq!(handed(&service, &root, record, SERVICE), Ok(()));
        assert_eq!(owner(&service), Some((0, 0)), "{record:?}");
    }

    let fresh = root.join("config/fresh");
    assert_eq!(make(&fresh, &root), Ok(()));
    assert!(rooted(&fresh, &root, &planted));
    assert_eq!(handed(&fresh, &root, &planted, SERVICE), Ok(()));
    assert_eq!(owner(&fresh), Some(SERVICE));
    assert_eq!(handed(&service, &root, &roots, SERVICE), Ok(()));
    assert_eq!(owner(&service), Some(SERVICE));
}

/// A file made where one of this run's was taken away is not taken for it, though the platform
/// gives it the same inode.
#[test]
fn a_file_made_after_another_is_gone_is_not_taken_for_it() {
    let (dir, _, _) = stack();
    let seen = |at: &Path| {
        std::fs::File::open(at)
            .ok()
            .and_then(|held| super::identity(held.as_fd()))
    };
    let at = dir.path().join("one");
    assert!(std::fs::create_dir(&at).is_ok());
    let first = seen(&at);
    assert!(first.is_some(), "this volume keeps when a file was made");
    assert_eq!(seen(&at), first);
    let began = std::fs::metadata(&at).and_then(|found| found.created());
    assert_eq!(first.map(|(_, _, began)| began), began.ok());
    assert!(std::fs::remove_dir(&at).is_ok());
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert!(std::fs::create_dir(&at).is_ok());

    assert_ne!(seen(&at), first);
}

/// Root makes what it takes away again only where nobody else can change what the name leads to,
/// and anybody else where the system says.
#[test]
fn a_directory_for_a_while_that_somebody_else_could_change_is_not_roots() {
    let dir = Scratch::new("temporary");
    let as_root = std::fs::symlink_metadata(dir.path()).is_ok_and(|found| found.uid() == 0);
    let named = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let shared = PathBuf::from("/tmp");

    let kept = if as_root { &named } else { &shared };
    assert_eq!(&kept_from_others(named.clone(), true), kept);
    assert_eq!(kept_from_others(named.clone(), false), named);

    let open = std::fs::Permissions::from_mode(0o777);
    assert!(std::fs::set_permissions(&named, open).is_ok());
    assert_eq!(kept_from_others(named, true), shared);
}

/// A record that names nothing, or that a link nobody may follow stands on the way to, is not
/// root's alone; one that is not there is, where only root could put it there.
#[test]
fn a_record_is_roots_alone_only_where_its_way_can_be_told() {
    let dir = Scratch::new("alone");
    let round = dir.path().join("round");
    assert!(symlink(&round, &round).is_ok());

    for record in [Path::new(""), Path::new("/"), &round.join("record")] {
        assert!(!roots_alone(record), "{record:?}");
    }
    assert!(roots_alone(Path::new("/lemonfiber-is-not-here")));
}
