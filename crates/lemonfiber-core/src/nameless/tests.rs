use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::volumed::Volumed;

use super::{
    carried, cleared, differing, files, links, made_beside, weighed, Untold, Volume, FILES,
};
use crate::held::entries::{Entry, Taken};
use crate::held::Refused;
use crate::ports::docker::{Owner, Trees as _};

fn owner() -> Owner {
    Owner {
        project: "lemonfiber".to_owned(),
        service: "books".to_owned(),
    }
}

/// The volume the books lie in.
fn volume() -> String {
    Volumed::given(1)
}

/// An engine keeping two books.
fn library() -> Arc<Volumed> {
    let held: &[(&str, &str)] = &[("Author/Title (1)/a.epub", "a book"), ("metadata.db", "db")];
    Volumed::holding(&[(volume().as_str(), held)])
}

/// The mount in `dir`, its parent made.
fn mount(dir: &Scratch) -> PathBuf {
    let tree = dir.path().join("books");
    assert!(std::fs::create_dir_all(&tree).is_ok());
    tree.join("library")
}

/// Weigh the books `engine` keeps and carry them into `mount` through `hands`.
async fn moved(engine: &Volumed, hands: &Handing, mount: &Path) -> Result<(), Refused> {
    let name = volume();
    let volume = Volume {
        engine,
        name: &name,
    };
    let weighed = Arc::new(weighed(&volume, &owner()).await?);
    carried(&volume, hands, &owner(), mount, (weighed, Arc::new(Untold))).await
}

/// What stands beside `mount` in its tree, by name.
fn standing(mount: &Path) -> Vec<String> {
    let above = mount.parent().unwrap_or(mount);
    let mut names: Vec<String> = std::fs::read_dir(above)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn text(at: &Path) -> Option<String> {
    std::fs::read_to_string(at).ok()
}

#[tokio::test]
async fn every_file_is_carried_with_its_owner_and_the_volume_is_only_read() {
    for made in [false, true] {
        let dir = Scratch::new("nameless-carried");
        let mount = mount(&dir);
        assert!(!made || std::fs::create_dir(&mount).is_ok());
        let (engine, hands) = (library(), Handing::willing());
        engine.again(&volume(), "second.epub", "Author/Title (1)/a.epub");

        let done = moved(&engine, &hands, &mount).await;

        assert!(done.is_ok(), "{done:?}");
        let book = mount.join("Author/Title (1)/a.epub");
        assert_eq!(text(&book).as_deref(), Some("a book"));
        assert_eq!(text(&mount.join("second.epub")).as_deref(), Some("a book"));
        assert_eq!(text(&mount.join("metadata.db")).as_deref(), Some("db"));
        assert_eq!(hands.owner(&book), (911, 1911, 0o640));
        assert_eq!(standing(&mount), ["library"]);
    }
}

#[tokio::test]
async fn what_a_volume_holds_is_counted_without_its_links() {
    let engine = library();
    engine.link(&volume(), "out", "/etc/passwd");
    let name = volume();
    let weighed = weighed(
        &Volume {
            engine: engine.as_ref(),
            name: &name,
        },
        &owner(),
    )
    .await
    .unwrap_or_default();

    assert_eq!(files(&weighed.taken), 2);
    assert_eq!(weighed.taken.bytes(), 8);
    assert_eq!(links(&weighed.taken), [PathBuf::from("out")]);
}

#[tokio::test]
async fn a_link_in_the_volume_is_left_out_and_nothing_is_written_through_it() {
    let dir = Scratch::new("nameless-link");
    let mount = mount(&dir);
    let elsewhere = dir.path().join("elsewhere");
    assert!(std::fs::create_dir(&elsewhere).is_ok());
    let engine = library();
    engine.link(&volume(), "aside", &elsewhere.display().to_string());

    let done = moved(&engine, &Handing::willing(), &mount).await;

    assert!(done.is_ok(), "{done:?}");
    assert!(std::fs::symlink_metadata(mount.join("aside")).is_err());
    assert!(std::fs::read_dir(&elsewhere).is_ok_and(|held| held.count() == 0));
}

#[tokio::test]
async fn a_name_that_climbs_out_of_the_volume_is_refused_and_writes_nothing() {
    let dir = Scratch::new("nameless-climbing");
    let mount = mount(&dir);
    let engine = library();
    engine.planted(&volume(), "../../outside");

    let done = moved(&engine, &Handing::willing(), &mount).await;

    let said = done.err().map(|why| why.to_string()).unwrap_or_default();
    assert!(said.contains("../../outside"), "{said}");
    assert!(said.contains("was not asked for"), "{said}");
    assert_eq!(standing(&mount), Vec::<String>::new());
}

#[tokio::test]
async fn a_name_no_copy_takes_is_refused_rather_than_left_out() {
    let dir = Scratch::new("nameless-reserved");
    let mount = mount(&dir);
    for name in [".kept-1/a.epub", ".restoring"] {
        let engine = library();
        engine.wrote(&volume(), name, "a book");

        let done = moved(&engine, &Handing::willing(), &mount).await;

        let said = done.err().map(|why| why.to_string()).unwrap_or_default();
        assert!(said.contains("would be left out"), "{name}: {said}");
        assert_eq!(standing(&mount), Vec::<String>::new());
    }
}

#[tokio::test]
async fn a_copy_that_was_cut_off_is_taken_away_and_made_again() {
    let dir = Scratch::new("nameless-again");
    let mount = mount(&dir);
    for left in made_beside(&mount) {
        assert!(std::fs::create_dir(&left).is_ok());
        assert!(std::fs::write(left.join("half.epub"), "ha").is_ok());
    }

    let done = moved(&library(), &Handing::willing(), &mount).await;

    assert!(done.is_ok(), "{done:?}");
    assert!(!mount.join("half.epub").exists());
    assert!(mount.join("metadata.db").exists());
    assert_eq!(standing(&mount), ["library"]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_planted_where_the_copy_goes_is_removed_and_never_followed() {
    let dir = Scratch::new("nameless-planted");
    let mount = mount(&dir);
    let elsewhere = dir.path().join("elsewhere");
    assert!(std::fs::create_dir(&elsewhere).is_ok());
    assert!(std::fs::write(elsewhere.join("theirs"), "kept").is_ok());
    for planted in made_beside(&mount) {
        assert!(std::os::unix::fs::symlink(&elsewhere, planted).is_ok());
    }

    let done = moved(&library(), &Handing::willing(), &mount).await;

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(standing(&mount), ["library"]);
    let held = std::fs::read_dir(&elsewhere).map(Iterator::count);
    assert_eq!(held.ok(), Some(1));
    assert_eq!(text(&elsewhere.join("theirs")).as_deref(), Some("kept"));
}

#[tokio::test]
async fn a_mount_that_holds_something_by_the_end_is_left_as_it_is() {
    let dir = Scratch::new("nameless-full");
    let mount = mount(&dir);
    assert!(std::fs::create_dir(&mount).is_ok());
    assert!(std::fs::write(mount.join("theirs"), "kept").is_ok());

    let done = moved(&library(), &Handing::willing(), &mount).await;

    assert!(matches!(done, Err(Refused::Here { at, .. }) if at == mount));
    assert_eq!(text(&mount.join("theirs")).as_deref(), Some("kept"));
    assert_eq!(standing(&mount), ["library"]);
}

#[tokio::test]
async fn a_copy_that_cannot_be_made_leaves_the_mount_empty_and_nothing_beside_it() {
    let changing = library();
    changing.changing(&volume(), "metadata.db", "longer than it was");
    let stopping = library();
    stopping.stopping_after(1);
    for (what, engine, hands) in [
        ("changed", changing, Handing::willing()),
        ("stopped", stopping, Handing::willing()),
        ("full", library(), Handing::unpacking_nothing()),
        ("silent", library(), Handing::silent()),
    ] {
        let dir = Scratch::new("nameless-refused");
        let mount = mount(&dir);

        let done = moved(&engine, &hands, &mount).await;

        assert!(done.is_err(), "{what}");
        assert_eq!(standing(&mount), Vec::<String>::new(), "{what}");
    }
}

#[test]
fn a_copy_is_held_to_owners_only_where_the_platform_keeps_them() {
    let taken = |user: u64, size: u64| Taken {
        entries: vec![Entry {
            name: Path::new(FILES).join("a.epub"),
            size: Some(size),
            user,
            group: 1,
            mode: 0o640,
        }],
        apart: Vec::new(),
    };

    assert!(differing(&taken(911, 5), &taken(911, 5), true).is_none());
    assert!(differing(&taken(911, 5), &taken(501, 5), true).is_some());
    assert!(differing(&taken(911, 5), &taken(501, 5), false).is_none());
    assert!(differing(&taken(911, 5), &taken(911, 4), false).is_some());
    let planted = Taken {
        apart: vec![PathBuf::from("files/planted")],
        ..taken(911, 5)
    };
    assert!(differing(&taken(911, 5), &planted, false).is_some());
}

#[tokio::test]
async fn a_volume_is_never_written_and_leaves_nothing_to_sweep() {
    let engine = library();
    let name = volume();
    let volume = Volume {
        engine: engine.as_ref(),
        name: &name,
    };

    let written = volume.write(&owner(), &[], Box::new(|_| Ok(()))).await;

    assert!(written.is_err_and(|why| why.to_string().contains("only read")));
    assert!(volume.swept("lemonfiber").await.is_ok());
}

#[tokio::test]
async fn what_cannot_be_cleared_beside_a_mount_is_named() {
    let dir = Scratch::new("nameless-uncleared");
    let file = dir.path().join("file");
    assert!(std::fs::write(&file, "x").is_ok());

    let cleared = cleared(Handing::willing().as_ref(), &owner(), &file.join("library")).await;

    assert_eq!(cleared.is_err(), cfg!(unix));
}
