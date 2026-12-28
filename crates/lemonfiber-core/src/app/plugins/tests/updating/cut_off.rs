//! An update that was cut off: put back or finished by the next act, and what goes ahead
//! while it cannot be.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::super::{answering, document, on, record_of, stack_of, REPINNED};
use super::keeping::{archived, cut_off, held, kept, machine, root, updated, EARLIER, NEWER};
use crate::app::fixtures::FakeArchive;
use crate::app::plugins::aside::{self, Aside};
use crate::app::{dispatch, engine, Command, Ctx};
use crate::archive::Fault;
use crate::ports::docker::{Health, Lifecycle};

/// A machine whose update to 1.3.0 did not hold, and whose data could not go back.
async fn stuck(name: &str) -> Ctx {
    let ctx = archived(machine(name).await, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
    })
    .with_http(answering(503));
    assert!(updated(&ctx, name).await.is_some());
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    ctx
}

#[tokio::test]
async fn data_that_cannot_go_back_is_tried_again_by_the_next_act_before_anything_starts() {
    let ctx = archived(machine("kept-stuck").await, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
    })
    .with_http(answering(503));

    let failed = updated(&ctx, "kept-stuck").await;

    let said = failed
        .as_ref()
        .and_then(|one| one.install.reversed.as_ref())
        .map(|back| back.left.clone())
        .unwrap_or_default();
    assert!(said
        .iter()
        .any(|one| one.because.contains("the disk is full")));
    assert_eq!(
        failed
            .and_then(|one| one.restored)
            .map(|back| (back.placed, back.running)),
        Some((false, false))
    );
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    let refused = dispatch(Command::Undo { run: None }, &ctx).await.err();
    assert_eq!(
        refused.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("UPDATE-7")
    );
    assert!(dispatch(Command::Version, &ctx).await.is_ok());

    let mut absent = archived(ctx, |_| ());
    absent.seams.engine = Arc::new(Reporting::absent());
    let unseen = aside::mended(&absent).await.err();
    assert!(unseen
        .and_then(|one| one.detail)
        .is_some_and(|why| why.contains("what runs could not be read")));

    let mut there = absent;
    there.seams.engine = Arc::new(Reporting::holding(
        &["komga"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    there.dry_run = true;
    assert!(aside::mended(&there).await.is_ok());
    assert_eq!(kept(&there), vec!["komga.coming"]);

    there.dry_run = false;
    let heard = Arc::new(Heard::default());
    there.narrator = heard.clone();
    assert!(aside::mended(&there).await.is_ok());
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("1.2.0 is put back on, with its data")));
    assert_eq!(held(&there).as_deref(), Some(EARLIER));
    assert!(!document(&there).contains(REPINNED));
    assert_eq!(kept(&there), Vec::<String>::new());
}

/// A machine that restarted in the middle of an update has it put back by the start of its
/// boot, which waits for the engine first; an engine that never comes is said as that, and
/// where the version cannot be put back the rest starts without it, and that is said.
#[tokio::test(start_paused = true)]
async fn the_start_of_a_boot_puts_an_update_that_was_cut_off_back() {
    let stuck = |vault: &mut FakeArchive| vault.extract = Err(Fault::new("the disk is full"));
    let ctx = archived(machine("kept-booted").await, stuck).with_http(answering(503));
    assert!(updated(&ctx, "kept-booted").await.is_some());
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    let mut returning = crate::autostart::Returning::default().answering(true);
    returning.started(&["library".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);

    let mut absent = ctx.clone();
    absent.seams.engine = Arc::new(Reporting::absent());
    let nothing = dispatch(Command::AtBoot, &absent).await;
    assert!(nothing.is_ok(), "{nothing:?}");
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    let started = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut left = ctx.clone();
    left.seams.runner = started.clone();
    let rest = dispatch(Command::AtBoot, &left).await;
    assert!(rest.is_ok(), "{rest:?}");
    let ups: Vec<Vec<String>> = started
        .seen()
        .into_iter()
        .filter(|call| call.iter().any(|word| word == "up"))
        .collect();
    assert!(!ups.is_empty());
    assert!(!ups.iter().flatten().any(|word| word == "komga"), "{ups:?}");
    let raised = crate::app::conditions::load(&ctx)
        .get(crate::app::boot::CHECK)
        .map(|condition| condition.summary.clone())
        .unwrap_or_default();
    assert!(raised.contains("An update of komga"), "{raised}");
    assert!(
        raised.contains("komga and what runs through it"),
        "{raised}"
    );
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    let mut waking = archived(ctx, |_| ());
    waking.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy).waking_after(3),
    );
    let _ = dispatch(Command::AtBoot, &waking).await;
    assert_eq!(held(&waking).as_deref(), Some(EARLIER));
    assert!(!document(&waking).contains(REPINNED));
    assert_eq!(kept(&waking), Vec::<String>::new());
}

#[tokio::test]
async fn an_update_cut_off_once_it_was_recorded_is_finished() {
    let ctx = machine("kept-finished").await;
    assert!(updated(&ctx, "kept-finished").await.is_some());
    cut_off(&ctx);
    assert!(std::fs::write(root(&ctx).join("komga"), "in the way").is_ok());

    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    assert!(std::fs::remove_file(root(&ctx).join("komga")).is_ok());
    let mut unread = ctx.clone();
    unread.stack = crate::test_support::nowhere();
    let refused = aside::mended(&unread).await.err();
    assert!(refused.is_some_and(|why| why.summary.contains("could not be finished yet")));

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(kept(&ctx), vec!["komga"]);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

#[tokio::test]
async fn what_an_update_left_of_a_plugin_no_longer_installed_goes() {
    let ctx = machine("kept-gone").await;
    assert!(updated(&ctx, "kept-gone").await.is_some());
    cut_off(&ctx);
    assert!(std::fs::remove_file(super::super::record_of(&ctx)).is_ok());

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(kept(&ctx), Vec::<String>::new());
}

/// An update cut off before anything of it was written leaves the version as it was, and what
/// it stopped is said, with what starts it.
#[tokio::test]
async fn an_update_cut_off_before_it_wrote_anything_is_said() {
    let mut ctx = machine("kept-partial").await;
    assert!(std::fs::create_dir_all(root(&ctx).join("komga.coming/state")).is_ok());
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(kept(&ctx), Vec::<String>::new());
    assert!(heard.said().iter().any(|line| line.contains("komga")
        && line.contains("before it changed anything")
        && line.contains("lemonfiber up")));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

/// An act beside an update that runs still waits for it, and takes nothing of it for one that
/// was cut off.
#[tokio::test]
async fn an_update_that_runs_still_is_waited_for() {
    let files = Arc::new(Remembering::default());
    let ctx = machine("kept-waiting").await.with_filesystem(files);
    assert!(std::fs::create_dir_all(root(&ctx).join("komga.coming")).is_ok());
    let running = engine::claimed(&ctx, "plugin update").await;

    let (waited, stood) = tokio::join!(aside::mended(&ctx), async {
        let stood = kept(&ctx);
        if let Ok(claim) = running {
            engine::released(claim).await;
        }
        stood
    });

    assert!(waited.is_ok());
    assert_eq!(stood, vec!["komga.coming"]);
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

/// What it shipped not going back keeps the version from being taken for whole.
#[tokio::test]
async fn what_a_version_shipped_goes_back_with_it_or_it_is_tried_again() {
    let ctx = archived(stuck("kept-shipped").await, |_| ());
    let shipped = crate::app::plugins::kept::root(&ctx, "komga").unwrap_or_default();
    let _ = std::fs::remove_dir_all(&shipped);
    assert!(std::fs::write(&shipped, "in the way").is_ok());

    let refused = aside::mended(&ctx).await.err();

    let why = refused.and_then(|one| one.detail).unwrap_or_default();
    assert!(
        why.contains("what it shipped could not be put back"),
        "{why}"
    );
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    assert!(std::fs::remove_file(&shipped).is_ok());
    assert!(aside::mended(&ctx).await.is_ok());
    assert!(shipped.join("config/komga/start.yml").exists());
}

/// Nothing of the newer version is taken off while the record that names it cannot be written
/// back.
#[tokio::test]
async fn a_record_that_cannot_be_written_leaves_the_version_it_names_on() {
    let ctx = machine("kept-unrecorded").await;
    assert!(updated(&ctx, "kept-unrecorded").await.is_some());
    cut_off(&ctx);
    let about = std::fs::read_to_string(root(&ctx).join("komga.coming/about.json"));
    let aside: Option<Aside> = serde_json::from_str(&about.unwrap_or_default()).ok();
    let Some(aside) = aside else {
        unreachable!("the update kept the version it replaced");
    };
    let mut names = crate::plugin::Register::empty();
    assert!(names.record(aside.was.clone()).is_ok());
    let record = record_of(&ctx);
    let mut staging = record.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    let staging = record.with_file_name(staging);
    assert!(std::fs::create_dir_all(&staging).is_ok());

    let (back, restored) = aside::put_back(&ctx, &aside, &names, &stack_of(&ctx)).await;

    assert!(!restored.placed);
    assert!(back
        .left
        .iter()
        .any(|one| one.because.contains("it stays at 1.3.0")));
    assert!(document(&ctx).contains(REPINNED));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    assert!(std::fs::remove_dir(&staging).is_ok());
    let (_, restored) = aside::put_back(&ctx, &aside, &names, &stack_of(&ctx)).await;
    assert!(restored.placed);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

/// A backup and what takes something away go ahead while a version cannot be put back, and the
/// backup says what stands half-way in it.
#[tokio::test]
async fn a_backup_goes_ahead_and_names_what_stands_half_way() {
    let mut ctx = stuck("kept-backed").await;
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    let refused = |outcome: Result<crate::app::Outcome, Box<crate::error::Problem>>| {
        outcome.err().map(|why| why.code.to_string())
    };

    let backed = dispatch(Command::Backup { service: None }, &ctx).await;
    let listed = dispatch(Command::Forget { confirm: false }, &ctx).await;

    assert_ne!(refused(backed).as_deref(), Some("UPDATE-7"));
    assert_ne!(refused(listed).as_deref(), Some("UPDATE-7"));
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("this backup holds its data as it stands")));
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
}
