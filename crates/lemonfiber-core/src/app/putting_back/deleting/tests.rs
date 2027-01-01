use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::walking::Walking;

use super::disk::{MOST, TOO_MUCH, UNFOUND, UNREADABLE, here, standing};
use super::{Became, Deleting, became, offer};
use crate::app::Ctx;
use crate::collected::Unit;
use crate::ports::occupancy::Occupant;
use crate::ports::service::MusicUnit;
use crate::test_support::a_context;

/// An album with `files` of one mebibyte standing for it.
fn album(files: Option<u64>) -> Deleting {
    Deleting {
        target: "lidarr".to_owned(),
        unit: Unit::Music(MusicUnit::Album),
        title: "Kind of Blue".to_owned(),
        reference: "mbid-kind-of-blue".to_owned(),
        files,
        bytes: files.map(|files| files << 20),
        uncounted: None,
        became: None,
        at: Vec::new(),
    }
}

fn file(path: &str) -> Occupant {
    Occupant {
        path: PathBuf::from(path),
        bytes: 1,
        identity: None,
    }
}

#[test]
fn an_offer_is_another_once_a_file_was_added_or_another_run_is_named() {
    let read = offer("1000", &[album(Some(12))]);

    assert_eq!(read, offer("1000", &[album(Some(12))]));
    assert_ne!(read, offer("1000", &[album(Some(13))]));
    assert_ne!(read, offer("1000", &[album(None)]));
    assert_ne!(read, offer("2000", &[album(Some(12))]));
    assert_eq!(offer("1000", &[]), None);
}

#[test]
fn a_title_is_said_with_its_files_and_with_what_became_of_them() {
    let became = |became| Deleting {
        became,
        ..album(Some(1))
    };
    assert_eq!(
        became(None).said(),
        "the album Kind of Blue: 1 file, 1.0 MiB"
    );
    assert_eq!(
        became(None).outcome(),
        "the album Kind of Blue: lidarr was not asked to delete anything"
    );
    assert_eq!(
        became(Some(Became::Gone)).outcome(),
        "the album Kind of Blue: 1 file, 1.0 MiB, and gone"
    );
    assert_eq!(
        became(Some(Became::Unread {
            why: "the disk is away".to_owned()
        }))
        .outcome(),
        "the album Kind of Blue: lidarr was asked to delete every file held for it, and \
         whether they are gone is not known, since the disk is away"
    );
}

/// A machine whose data root is the folder `root` of the real disk.
fn on_disk(root: &Path) -> Ctx {
    let env = root.join(".env");
    let _ = std::fs::write(&env, format!("DATA_ROOT={}\n", root.join("data").display()));
    let mut ctx = a_context()
        .build()
        .with_filesystem(Arc::new(lemonfiber_adapters::Disk))
        .with_occupancy(Arc::new(lemonfiber_adapters::Disk));
    ctx.settings.env_file = Some(env);
    ctx
}

/// A real folder with a book in the data root and a file beside that root.
fn library(tag: &str) -> Scratch {
    let root = Scratch::named(tag);
    let book = root.join("data/media/books/Harbour");
    let _ = std::fs::create_dir_all(&book);
    let _ = std::fs::create_dir_all(root.join("private"));
    let _ = std::fs::write(book.join("one.epub"), "1234");
    let _ = std::fs::write(book.join("two.epub"), "123456");
    let _ = std::fs::write(root.join("private/key"), "secret");
    root
}

/// How many files stand at `held`, or why that is not known.
async fn standing_at(ctx: &Ctx, held: &[&str]) -> Result<(usize, u64), &'static str> {
    let held: Vec<String> = held.iter().map(|path| (*path).to_owned()).collect();
    let at = here(ctx, &held).await?;
    standing(ctx, &at)
        .await
        .map(|tally| (tally.files, tally.logical))
}

#[tokio::test]
async fn a_folder_a_file_and_one_within_the_other_are_each_counted_once() {
    let root = library("undo-counted");
    let ctx = on_disk(&root);
    let folder = "/data/media/books/Harbour";
    let file = "/data/media/books/Harbour/one.epub";

    assert_eq!(standing_at(&ctx, &[folder]).await, Ok((2, 10)));
    assert_eq!(standing_at(&ctx, &[file]).await, Ok((1, 4)));
    assert_eq!(standing_at(&ctx, &[file, folder]).await, Ok((2, 10)));
    assert_eq!(standing_at(&ctx, &[folder, file]).await, Ok((2, 10)));
}

#[tokio::test]
async fn a_place_outside_the_data_folder_is_not_counted() {
    let root = library("undo-outside");
    let ctx = on_disk(&root);

    for named in [
        "/data/../private",
        "/data/media/../../private/key",
        "/data",
        "/data/",
        "/etc/passwd",
        "/database/media",
        "media/books/Harbour",
        "",
    ] {
        assert_eq!(
            standing_at(&ctx, &["/data/media/books/Harbour", named]).await,
            Err("its curator named a place outside the data folder"),
            "{named}"
        );
    }
    assert_eq!(
        standing_at(&ctx, &["/data/media/books/Nowhere"]).await,
        Err(UNFOUND)
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_out_of_the_data_folder_is_not_counted_and_none_within_a_folder_is_followed() {
    let root = library("undo-links");
    let ctx = on_disk(&root);
    let book = root.join("data/media/books/Harbour");
    let link = |to: PathBuf, at: PathBuf| {
        let _ = std::os::unix::fs::symlink(to, at);
    };
    link(root.join("private"), root.join("data/media/books/Away"));
    link(root.join("private"), book.join("away"));
    link(book.clone(), book.join("round"));

    for named in ["/data/media/books/Away", "/data/media/books/Away/key"] {
        assert_eq!(
            standing_at(&ctx, &[named]).await,
            Err("its curator named a place outside the data folder"),
            "{named}"
        );
    }
    let stands = standing_at(&ctx, &["/data/media/books/Harbour"]).await;
    assert_eq!(stands.map(|(files, _)| files), Ok(4));
}

#[tokio::test]
async fn a_count_ends_at_its_number_of_entries() {
    let many = |files| {
        a_context().build().with_occupancy(Walking::holding(
            (0..files)
                .map(|number| file(&format!("/srv/books/{number}")))
                .collect(),
        ))
    };
    let named = [PathBuf::from("/srv/books")];

    let most = standing(&many(MOST), &named).await;
    let more = standing(&many(MOST + 1), &named).await;

    assert_eq!(most.map(|tally| tally.files), Ok(MOST));
    assert_eq!(more, Err(TOO_MUCH));
}

#[tokio::test(start_paused = true)]
async fn a_count_ends_at_its_time() {
    let ctx = a_context().build().with_occupancy(Walking::unending());
    let began = tokio::time::Instant::now();

    let stands = standing(&ctx, &[PathBuf::from("/srv/books")]).await;

    assert_eq!(stands, Err(TOO_MUCH));
    assert_eq!(began.elapsed().as_secs(), 10);
}

#[tokio::test(start_paused = true)]
async fn looking_for_what_became_of_files_ends_in_half_a_minute_as_not_known() {
    let ctx = a_context().build().with_occupancy(Walking::taking(
        vec![file("/srv/music/Kind of Blue/one.flac")],
        Duration::from_secs(9),
    ));
    let one = Deleting {
        at: vec![PathBuf::from("/srv/music/Kind of Blue")],
        ..album(Some(1))
    };
    let began = tokio::time::Instant::now();

    let became = became(&ctx, &one).await;

    assert_eq!(
        became,
        Became::Unread {
            why: TOO_MUCH.to_owned()
        }
    );
    assert_eq!(began.elapsed().as_secs(), 30);
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_not_known() {
    let ctx = a_context()
        .build()
        .with_occupancy(Walking::refusing("denied"));

    let refused = standing(&ctx, &[PathBuf::from("/srv/books/a.epub")]).await;

    assert_eq!(refused, Err(UNREADABLE));
}

#[tokio::test]
async fn a_file_its_folder_no_longer_names_is_not_known() {
    let root = library("undo-unlisted");
    let book = std::fs::canonicalize(root.join("data/media/books/Harbour/one.epub"));
    let ctx = on_disk(&root).with_occupancy(Walking::leaving_out(&book.unwrap_or_default()));

    assert_eq!(
        standing_at(&ctx, &["/data/media/books/Harbour/one.epub"]).await,
        Err(UNREADABLE)
    );
}
