//! A service's directories, read and written through a container that is never started.

#![cfg(unix)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::fake::{self, Reply};
use lemonfiber_adapters::Daemon;
use lemonfiber_ports::docker::{Giving, Owner, Taking, Trees as _, Unmoved};

/// What the engine says to a container it made.
fn made() -> Reply {
    Reply::Body(201, r#"{"Id":"c1","Warnings":[]}"#.to_owned())
}

/// An engine that makes a container, answers for its archive with `archive`, and lets the
/// container go.
fn answering(name: &str, archive: Reply) -> fake::Engine {
    fake::engine(
        name,
        vec![
            ("/archive", archive),
            ("containers/create", made()),
            ("containers/c1", Reply::Body(204, String::new())),
        ],
    )
}

fn owner() -> Owner {
    Owner {
        project: "lemonfiber".to_owned(),
        service: "sonarr".to_owned(),
    }
}

fn trees() -> Vec<PathBuf> {
    vec![PathBuf::from("/srv/config/sonarr")]
}

/// What reads an archive to its end, and where it keeps what it read.
fn keeping() -> (Taking, Arc<Mutex<Vec<u8>>>) {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&kept);
    let taking: Taking = Box::new(move |archive| {
        let mut read = Vec::new();
        archive.read_to_end(&mut read)?;
        let _ = into.lock().map(|mut into| *into = read);
        Ok(())
    });
    (taking, kept)
}

/// How many of `asked` hold `route`.
fn times(asked: &[String], route: &str) -> usize {
    asked.iter().filter(|path| path.contains(route)).count()
}

#[tokio::test]
async fn a_services_directories_are_read_through_a_container_never_started_and_removed_after() {
    let archive = "an archive ".repeat(20_000);
    let mut engine = answering("trees-read", Reply::Body(200, archive.clone()));
    let (taking, kept) = keeping();

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), &trees(), taking)
        .await;

    assert!(taken.is_ok(), "{taken:?}");
    let kept = kept.lock().map(|kept| kept.clone()).unwrap_or_default();
    assert_eq!(kept, archive.into_bytes());
    let asked = engine.asked_for();
    assert_eq!(times(&asked, "/start"), 0, "{asked:?}");
    assert_eq!(times(&asked, "containers/c1?"), 1, "removed: {asked:?}");
    assert_eq!(times(&asked, "images/create"), 0, "{asked:?}");
    engine.stop().await;
}

#[tokio::test]
async fn an_archive_is_handed_to_the_engine_whole_and_the_container_removed_after() {
    let mut engine = answering("trees-written", Reply::Body(200, String::new()));
    let archive = "an archive ".repeat(20_000).into_bytes();
    let given = archive.clone();
    let giving: Giving = Box::new(move |out| out.write_all(&given));

    let written = Daemon::at(&engine.socket)
        .write(&owner(), &trees(), giving)
        .await;

    assert!(written.is_ok(), "{written:?}");
    assert!(engine.sent().contains(&archive));
    let asked = engine.asked_for();
    assert_eq!(times(&asked, "/start"), 0, "{asked:?}");
    assert_eq!(times(&asked, "containers/c1?"), 1, "removed: {asked:?}");
    engine.stop().await;
}

#[tokio::test]
async fn an_engine_that_stops_moving_an_archive_is_given_up_on_in_either_direction() {
    let still = Duration::from_millis(100);
    for (name, archive, reading) in [
        ("trees-still-read", Reply::Held, true),
        ("trees-still-written", Reply::Silent, false),
    ] {
        let mut engine = answering(name, archive);
        let daemon = Daemon::at(&engine.socket).given_up_after(still);

        let moved = if reading {
            daemon.read(&owner(), &trees(), keeping().0).await
        } else {
            let giving: Giving = Box::new(|out| out.write_all(b"one"));
            daemon.write(&owner(), &trees(), giving).await
        };

        assert!(matches!(&moved, Err(Unmoved::Engine(_))), "{moved:?}");
        let said = moved.err().map(|why| why.to_string()).unwrap_or_default();
        assert!(said.contains("moved nothing"), "{said}");
        assert_eq!(times(&engine.asked_for(), "containers/c1?"), 1);
        engine.stop().await;
    }
}

#[tokio::test]
async fn an_archive_that_keeps_moving_is_finished_however_long_it_takes() {
    let mut engine = answering("trees-slow", Reply::Body(200, String::new()));
    let giving: Giving = Box::new(|out| {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(100));
            out.write_all(b"piece")?;
            out.flush()?;
        }
        Ok(())
    });

    let written = Daemon::at(&engine.socket)
        .given_up_after(Duration::from_millis(500))
        .write(&owner(), &trees(), giving)
        .await;

    assert!(written.is_ok(), "{written:?}");
    assert!(engine.sent().contains(&b"piece".repeat(10)));
    engine.stop().await;
}

#[tokio::test]
async fn an_archive_that_cannot_be_made_says_why_and_leaves_no_container() {
    let mut engine = answering("trees-unmade", Reply::Body(200, String::new()));
    let giving: Giving = Box::new(|out| {
        out.write_all(b"the first half")?;
        Err(std::io::Error::other("the second half is gone"))
    });

    let written = Daemon::at(&engine.socket)
        .write(&owner(), &trees(), giving)
        .await;

    assert!(
        matches!(&written, Err(Unmoved::Here { reason }) if reason == "the second half is gone"),
        "{written:?}"
    );
    assert_eq!(times(&engine.asked_for(), "containers/c1?"), 1);
    engine.stop().await;
}

#[tokio::test]
async fn an_archive_the_engine_refuses_is_refused_in_the_engines_words() {
    let full = Reply::Body(500, r#"{"message":"no space left on device"}"#.to_owned());
    let mut engine = answering("trees-refused", full);
    let daemon = Daemon::at(&engine.socket);

    let taken = daemon.read(&owner(), &trees(), keeping().0).await;
    let written = daemon
        .write(&owner(), &trees(), Box::new(|out| out.write_all(b"one")))
        .await;

    for said in [taken, written] {
        assert!(matches!(&said, Err(Unmoved::Engine(_))), "{said:?}");
        let said = said.err().map(|why| why.to_string()).unwrap_or_default();
        assert!(said.contains("no space left"), "{said}");
    }
    assert_eq!(times(&engine.asked_for(), "containers/c1?"), 2);
    engine.stop().await;
}

#[tokio::test]
async fn an_archive_cut_off_half_way_is_refused_though_what_read_it_was_content() {
    let engine = answering("trees-cut", Reply::Short("half an archive".to_owned()));
    let content: Taking = Box::new(|archive| {
        let _ = archive.read_to_end(&mut Vec::new());
        Ok(())
    });

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), &trees(), content)
        .await;

    assert!(matches!(&taken, Err(Unmoved::Engine(_))), "{taken:?}");
    engine.stop().await;
}

#[tokio::test]
async fn what_stops_reading_an_archive_says_why() {
    let engine = answering("trees-stopped", Reply::Body(200, "piece ".repeat(500_000)));
    let stopping: Taking = Box::new(|_| Err(std::io::Error::other("a link leads outside")));

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), &trees(), stopping)
        .await;

    assert!(
        matches!(&taken, Err(Unmoved::Here { reason }) if reason == "a link leads outside"),
        "{taken:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn an_engine_without_the_image_that_holds_nothing_makes_it_from_nothing() {
    let absent = Reply::Body(404, r#"{"message":"No such image"}"#.to_owned());
    let mut engine = fake::engine(
        "trees-image",
        vec![
            ("containers/create", absent),
            ("images/create", Reply::Body(200, String::new())),
        ],
    );

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), &trees(), keeping().0)
        .await;

    assert!(taken.is_err());
    assert!(engine.sent().contains(&vec![0; 1024]));
    let asked = engine.asked_for();
    assert_eq!(times(&asked, "containers/create"), 2, "{asked:?}");
    assert_eq!(times(&asked, "images/create"), 1, "{asked:?}");
    assert_eq!(times(&asked, "fromImage"), 0, "no registry: {asked:?}");
    engine.stop().await;
}

#[tokio::test]
async fn an_image_that_cannot_be_made_is_refused_without_a_second_container() {
    let absent = Reply::Body(404, r#"{"message":"No such image"}"#.to_owned());
    let refused = Reply::Body(500, r#"{"message":"read-only file system"}"#.to_owned());
    let mut engine = fake::engine(
        "trees-unimaged",
        vec![("containers/create", absent), ("images/create", refused)],
    );

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), &trees(), keeping().0)
        .await;

    assert!(matches!(&taken, Err(Unmoved::Engine(_))), "{taken:?}");
    assert_eq!(times(&engine.asked_for(), "containers/create"), 1);
    engine.stop().await;
}

#[tokio::test]
async fn a_container_an_interrupted_copy_left_is_removed_before_another_of_its_name_is_made() {
    let taken = Reply::Body(409, r#"{"message":"the name is in use"}"#.to_owned());
    let mut engine = fake::engine(
        "trees-taken",
        vec![
            ("containers/create", taken),
            (
                "containers/lemonfiber-files-sonarr",
                Reply::Body(204, String::new()),
            ),
        ],
    );

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), &trees(), keeping().0)
        .await;

    assert!(matches!(&taken, Err(Unmoved::Engine(_))), "{taken:?}");
    let asked = engine.asked_for();
    let removed = asked
        .iter()
        .filter(|path| path.starts_with("/containers/lemonfiber-files-sonarr?"))
        .count();
    assert_eq!(removed, 1, "{asked:?}");
    assert_eq!(times(&asked, "containers/create"), 2, "{asked:?}");
    engine.stop().await;
}

#[tokio::test]
async fn every_container_an_interrupted_copy_left_is_swept_and_a_refusal_is_said() {
    let left = Reply::Body(200, r#"[{"Id":"c1"},{"Id":"c2"}]"#.to_owned());
    let mut engine = fake::engine(
        "trees-swept",
        vec![
            ("containers/json", left),
            ("containers/c", Reply::Body(204, String::new())),
        ],
    );

    let swept = Daemon::at(&engine.socket).swept("lemonfiber").await;

    assert!(swept.is_ok(), "{swept:?}");
    let asked = engine.asked_for();
    assert_eq!(times(&asked, "app.lemonfiber.files"), 1, "{asked:?}");
    assert_eq!(times(&asked, "containers/c1?"), 1, "{asked:?}");
    assert_eq!(times(&asked, "containers/c2?"), 1, "{asked:?}");
    engine.stop().await;

    let silent = fake::engine("trees-unswept", Vec::new());
    let refused = Daemon::at(&silent.socket).swept("lemonfiber").await;
    assert!(refused.is_err());
    silent.stop().await;
}

#[tokio::test]
async fn every_container_that_runs_is_answered_whatever_project_it_is_of() {
    let running = r#"[{"Id":"c1","Names":["/files"],"State":"running","Mounts":[{"Source":"/srv"}]},
        {"Id":"c2","Names":["/still"],"State":"exited"}]"#;
    let engine = fake::engine(
        "trees-writing",
        vec![("containers/json", Reply::Body(200, running.to_owned()))],
    );

    let writing = Daemon::at(&engine.socket).writing().await;

    let named = writing.map(|all| all.into_iter().map(|one| one.name).collect::<Vec<_>>());
    assert_eq!(named.ok(), Some(vec!["files".to_owned()]));
    engine.stop().await;

    let silent = fake::engine("trees-unwritten", Vec::new());
    assert!(Daemon::at(&silent.socket).writing().await.is_err());
    silent.stop().await;
}
