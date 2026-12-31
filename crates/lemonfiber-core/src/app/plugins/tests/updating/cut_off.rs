//! An update that was cut off: put back or finished by the next act, and what goes ahead
//! while it cannot be.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::super::{
    answering, document, next, on, project_of, record_of, source, stack_of, updating, REPINNED,
};
use super::keeping::{
    archived, cut_off, database, held, kept, machine, root, updated, EARLIER, NEWER,
};
use crate::app::fixtures::FakeArchive;
use crate::app::plugins::aside::{self, Aside, Since};
use crate::app::{dispatch, engine, Command, Ctx};
use crate::archive::Fault;
use crate::ports::docker::{Health, Lifecycle};

/// A machine whose update to 1.3.0 did not hold, and whose data could not go back.
pub(super) async fn stuck(name: &str) -> Ctx {
    let ctx = archived(machine(name).await, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
    })
    .with_http(answering(503));
    assert!(updated(&ctx, name).await.is_some());
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    ctx
}

/// An act that writes the record of what is installed does not begin while an update that was cut
/// off cannot be settled, and does once it can.
#[tokio::test]
async fn an_act_on_the_record_does_not_begin_over_an_update_that_cannot_be_settled() {
    let ctx = stuck("kept-held").await;
    let begun = std::sync::atomic::AtomicBool::new(false);
    let act = || {
        Box::pin(async {
            begun.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
    };

    let refused = crate::app::plugins::while_held(&ctx, "credentials", act()).await;

    let code = refused.err().map(|one| one.code.to_string());
    assert_eq!(code.as_deref(), Some("UPDATE-7"));
    assert!(!begun.load(std::sync::atomic::Ordering::SeqCst));

    let ctx = archived(ctx, |_| ());
    let held = crate::app::plugins::while_held(&ctx, "credentials", act()).await;
    assert!(held.is_ok() && begun.load(std::sync::atomic::Ordering::SeqCst));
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

/// Whether the newer image was named and what the plugin held, at each start.
type Started = Vec<(bool, Option<String>)>;

/// Each start so far.
type Starts = Arc<std::sync::Mutex<Started>>;

/// What the plugin holds each time a container of it starts from here on, and on which image.
fn starting(ctx: &mut Ctx) -> Starts {
    let seen = Starts::default();
    let (project, data) = (project_of(ctx), database(ctx));
    let told = Arc::clone(&seen);
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        let is_newer = std::fs::read_to_string(&project).is_ok_and(|text| text.contains(REPINNED));
        if let Ok(mut told) = told.lock() {
            told.push((is_newer, std::fs::read_to_string(&data).ok()));
        }
    }));
    seen
}

/// The earlier version never starts on data the newer one wrote, wherever the way back was cut
/// off: with the project put back and the data not, with both put back and nothing started, and
/// where the copy is gone it does not start at all.
#[tokio::test]
async fn an_earlier_version_starts_on_the_data_kept_for_it_or_not_at_all() {
    for (name, data) in [("kept-between", NEWER), ("kept-unstarted", EARLIER)] {
        let mut ctx = archived(stuck(name).await, |_| ());
        assert!(!document(&ctx).contains(REPINNED));
        assert!(std::fs::write(database(&ctx), data).is_ok());
        let seen = starting(&mut ctx);

        assert!(aside::mended(&ctx).await.is_ok());

        let seen = seen.lock().map(|seen| seen.clone()).unwrap_or_default();
        assert!(!seen.is_empty(), "{name}");
        assert!(
            seen.iter()
                .all(|(newer, data)| !newer && data.as_deref() == Some(EARLIER)),
            "{name}: {seen:?}"
        );
    }

    let mut ctx = stuck("kept-copyless").await;
    let seen = starting(&mut ctx);

    assert!(aside::mended(&ctx).await.is_err());
    assert!(dispatch(
        Command::Up {
            forms: Vec::new(),
            offer: None
        },
        &ctx
    )
    .await
    .is_err());

    assert_eq!(seen.lock().map(|seen| seen.len()).ok(), Some(0));
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
}

/// The stack's own service beside the plugin's.
const STACKS: &str = "navidrome";

/// What `name`'s newer version is taken off to, its service having moved in place of
/// `replaced`: what was left undone, whether the version put back runs, and each start.
async fn taken_off(name: &str, replaced: &str) -> Option<(Vec<String>, bool, Started)> {
    let mut ctx = archived(stuck(name).await, |_| ());
    std::fs::write(database(&ctx), NEWER).ok()?;
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["komga", STACKS, "audiobookshelf"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    let about = std::fs::read_to_string(root(&ctx).join("komga.coming/about.json")).ok()?;
    let mut aside: Aside = serde_json::from_str(&about).ok()?;
    for placed in &mut aside.to.services {
        replaced.clone_into(&mut placed.service);
        placed.replaces = Some(replaced.to_owned());
    }
    let seen = starting(&mut ctx);
    let names = crate::app::plugins::read_or_empty(&ctx);
    let (back, restored) =
        aside::put_back(&ctx, &aside, &names, (&stack_of(&ctx), Since::Goes)).await;
    let left = back.left.into_iter().map(|one| one.because).collect();
    let seen = seen.lock().ok()?.clone();
    Some((left, restored.running, seen))
}

/// A version taken off in the place of the stack's own service starts nothing before the data is
/// back: the version put back starts its own service, and the stack's comes on after that where
/// that version has none of its name.
#[tokio::test]
async fn a_service_replaced_by_a_version_taken_off_starts_after_the_data_is_back() {
    for (name, replaced, starts) in [("kept-replacing", "komga", 1), ("kept-replaced", STACKS, 2)] {
        assert_eq!(
            taken_off(name, replaced).await,
            Some((
                Vec::new(),
                true,
                vec![(false, Some(EARLIER.to_owned())); starts]
            )),
            "{name}"
        );
    }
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

    crate::test_support::every_part_has_run(&ctx);
    let started = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut left = ctx.clone();
    left.seams.runner = started.clone();
    left.seams.engine = Arc::new(Reporting::holding(
        &lemonfiber_fixtures::stack::LIBRARY,
        Lifecycle::Running,
        Health::Healthy,
    ));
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
async fn an_update_whose_proofs_held_is_finished_where_it_was_cut_off_once_recorded() {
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
async fn what_an_update_left_of_a_plugin_no_longer_installed_is_moved_out_of_the_way() {
    let mut ctx = machine("kept-gone").await;
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    assert!(updated(&ctx, "kept-gone").await.is_some());
    cut_off(&ctx);
    let record = record_of(&ctx);
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    register.forget("komga");
    assert!(crate::app::record::keep(Some(&record), &register).is_ok());
    assert!(aside::mended(&ctx).await.is_ok());

    let left = kept(&ctx);
    assert!(
        left.len() == 1 && left.iter().all(|one| one.starts_with("komga.left-")),
        "{left:?}"
    );
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("was moved to")));
}

/// Where the record of what is installed is gone or empty, what the update kept stays, the
/// refusal names both in full, and what stops, copies or takes away still goes ahead. A boot
/// names what it leaves out.
#[tokio::test(start_paused = true)]
async fn a_lost_record_costs_nothing_that_was_kept_and_closes_no_way_out() {
    let ctx = machine("kept-lost").await;
    assert!(updated(&ctx, "kept-lost").await.is_some());
    cut_off(&ctx);
    let record = record_of(&ctx);
    let named = std::fs::read(&record).unwrap_or_default();
    let at = root(&ctx).join("komga.coming");
    let code = |came: Result<crate::app::Outcome, Box<crate::error::Problem>>| {
        came.err().map(|why| why.code.to_string())
    };

    for lost in [None, Some("\n")] {
        let _ = std::fs::remove_file(&record);
        assert!(lost.is_none_or(|text| std::fs::write(&record, text).is_ok()));

        let refused = aside::mended(&ctx).await.err();

        let said = refused.map(|why| format!("{} {}", why.summary, why.meaning));
        let said = said.unwrap_or_default();
        assert!(said.contains("is gone or empty"), "{said}");
        assert!(said.contains(&record.display().to_string()), "{said}");
        assert!(said.contains(&at.display().to_string()), "{said}");
        let left = aside::unmended(&ctx).await.unwrap_or_default();
        let services = left.iter().flat_map(|one| one.services.clone());
        assert_eq!(services.collect::<Vec<_>>(), vec!["komga"]);

        let waiting = crate::app::Waiting::Never;
        let open = [
            Command::Backup { service: None },
            Command::Forget {
                confirm: false,
                unseen: None,
            },
            Command::Down(crate::app::Teardown {
                forms: Vec::new(),
                wait: waiting,
            }),
            Command::Halt(crate::app::Halting {
                forms: Vec::new(),
                services: vec!["komga".to_owned()],
                wait: waiting,
            }),
            Command::Uninstall(crate::app::Removing {
                tier: crate::uninstall::Tier::Configuration,
                confirm: false,
                agreement: None,
                waiting,
            }),
        ];
        for command in open {
            let said = format!("{command:?}");
            let came = code(dispatch(command, &ctx).await);
            assert_ne!(came.as_deref(), Some("UPDATE-7"), "{said}");
        }
        assert_eq!(kept(&ctx), vec!["komga.coming"]);
    }

    assert!(std::fs::write(&record, named).is_ok());
    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(kept(&ctx), vec!["komga"]);
}

/// How often the history says a plugin moved to 1.3.0.
fn told(ctx: &Ctx) -> usize {
    let history = crate::app::history::history(ctx).ok();
    let changes = history.into_iter().flat_map(|one| one.changes);
    changes
        .filter(|change| change.did == "moved from 1.2.0 to 1.3.0")
        .count()
}

/// Take every update of a plugin out of the change record, as a restored one that never held
/// them is without.
pub(super) fn untold(ctx: &Ctx) {
    let journal = crate::app::targets::layout(ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let written = std::fs::read_to_string(&journal).unwrap_or_default();
    let moved = |line: &&str| {
        serde_json::from_str::<crate::journal::Change>(line)
            .is_ok_and(|one| matches!(one.kind, crate::journal::Kind::Updated { .. }))
    };
    let untold: String = written
        .lines()
        .filter(|line| !moved(line))
        .flat_map(|line| [line, "\n"])
        .collect();
    assert!(std::fs::write(&journal, untold).is_ok());
}

/// An update whose version could not be recorded is put back, and the history never says that
/// the plugin moved.
#[tokio::test]
async fn an_update_that_could_not_be_recorded_does_not_read_as_one_that_held() {
    let ctx = machine("kept-untold").await;
    let record = record_of(&ctx);
    let mut staging = record.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    assert!(std::fs::create_dir_all(record.with_file_name(staging)).is_ok());

    let done = updated(&ctx, "kept-untold").await;

    assert!(done.is_some_and(|one| !one.install.recorded
        && one
            .stopped
            .is_some_and(|why| why.contains("could not be written"))
        && one.restored.is_some_and(|back| back.placed)),);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(told(&ctx), 0);
}

/// An update cut off between its record and its line in the history gets that line when it is
/// finished, and once.
#[tokio::test]
async fn an_update_finished_after_it_was_cut_off_is_told_once() {
    let ctx = machine("kept-told").await;
    assert!(updated(&ctx, "kept-told").await.is_some());
    assert_eq!(told(&ctx), 1);
    untold(&ctx);
    assert_eq!(told(&ctx), 0);

    for _ in 0..2 {
        cut_off(&ctx);
        assert!(aside::mended(&ctx).await.is_ok());
        assert_eq!(told(&ctx), 1);
    }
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

/// A tree the version before did not have that cannot be taken away keeps it from being taken
/// for whole.
#[tokio::test]
async fn what_the_newer_version_made_goes_or_it_is_tried_again() {
    let ctx = archived(stuck("kept-made").await, |_| ());
    let tree = crate::plugin::mount_tree(&stack_of(&ctx), "komga");
    let _ = std::fs::remove_dir_all(&tree);
    assert!(std::fs::write(&tree, "in the way").is_ok());
    let refused = aside::mended(&ctx).await.err();
    let why = refused.and_then(|one| one.detail).unwrap_or_default();
    assert!(why.contains("mounts/komga"), "{why}");
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    assert!(std::fs::remove_file(&tree).is_ok());
    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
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

    let (back, restored) =
        aside::put_back(&ctx, &aside, &names, (&stack_of(&ctx), Since::Goes)).await;

    assert!(!restored.placed);
    assert!(back
        .left
        .iter()
        .any(|one| one.because.contains("it stays at 1.3.0")));
    assert!(document(&ctx).contains(REPINNED));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    assert!(std::fs::remove_dir(&staging).is_ok());
    let (_, restored) = aside::put_back(&ctx, &aside, &names, (&stack_of(&ctx), Since::Goes)).await;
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
    let listed = dispatch(
        Command::Forget {
            confirm: false,
            unseen: None,
        },
        &ctx,
    )
    .await;

    assert_ne!(refused(backed).as_deref(), Some("UPDATE-7"));
    assert_ne!(refused(listed).as_deref(), Some("UPDATE-7"));
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("this backup holds its data as it stands")));
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
}

/// What an update that was cut off keeps is never cleared for the next one: that is refused
/// with every file of it where it was.
#[tokio::test]
async fn an_update_does_not_begin_over_what_one_cut_off_keeps() {
    let ctx = stuck("kept-over").await;
    let at = root(&ctx).join("komga.coming");

    let refused = aside::begun(&ctx, "komga").err();

    assert_eq!(
        refused.map(|why| why.code.to_string()).as_deref(),
        Some("UPDATE-7")
    );
    assert!(at.join("about.json").exists());
    assert!(at.join("shipped/config/komga/start.yml").exists());
    let data = at.join("state/komga.tar.gz/config/komga/database.sqlite");
    assert_eq!(std::fs::read_to_string(data).ok().as_deref(), Some(EARLIER));
}

/// An update cut off after an act looked and before it held the stack is settled once it
/// does, and the act goes no further where it cannot be.
#[tokio::test]
async fn an_update_cut_off_while_an_act_waited_for_the_stack_is_settled_first() {
    let mut ctx = stuck("kept-late").await;
    let at = source("kept-late-next", &next());
    let code = |why: Box<crate::error::Problem>| why.code.to_string();
    let forms = ["library".to_owned()];

    let update = updating(&ctx, &at).await.err().map(code);
    let up = engine::up(&ctx, &forms, None).await.err().map(code);
    let switch = engine::switched(&ctx, &forms, None).await.err().map(code);

    let every = [update.as_deref(), up.as_deref(), switch.as_deref()];
    assert_eq!(every, [Some("UPDATE-7"); 3]);
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    let ctx = archived(ctx, |_| ());
    assert!(updating(&ctx, &at).await.is_ok());

    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("1.2.0 is put back on, with its data")));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
}
