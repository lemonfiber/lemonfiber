//! What this machine keeps of lemonfiber's, and taking it off, through the
//! dispatcher.
//!
//! From here rather than from a `#[cfg(test)]` module for the reason the forms
//! listing is: the app layer is compiled twice, and a path exercised only in-crate
//! has its coverage counted from the copy that never ran.
//!
//! Nothing reaches a real filesystem. Removal is the one operation that cannot be
//! let out into one and still be a test, and it is also the one where what was
//! *asked for* matters as much as what came back — a run that removed the wrong
//! directory answers exactly as a run that removed the right one does. So the eraser
//! is a fake that records, and the assertions are on the paths it was handed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::archive::{Archive, Archiving, Fault as ArchiveFault, Found, Reader, Space};
use lemonfiber_core::backup::{Existing, Item, Manifest};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::error::codes::gone::ANOTHER_READING;
use lemonfiber_core::error::codes::kept::{IN_USE, JOB_STAYS, USE_UNKNOWN};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::hosting::{Held, Manager, Standing};
use lemonfiber_core::stored::{Removal, Stored};
use lemonfiber_fixtures::erasing::Erasing;
use lemonfiber_fixtures::hosting::Hosting;
use lemonfiber_fixtures::support::Reporting;

/// An archive nothing here opens.
///
/// Every method refuses rather than answering plausibly: a test that reached one of
/// these has found something, and a helpful empty answer would hide it.
struct Unasked;

#[async_trait::async_trait]
impl Archive for Unasked {
    async fn space(&self, _dir: &Path, _items: &[Item]) -> Result<Space, ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }

    async fn found(&self, _items: &[Item]) -> Result<Vec<Found>, ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }
    async fn write(
        &self,
        _dest: &Path,
        _manifest: &Manifest,
        _items: &[Item],
        _meter: std::sync::Arc<dyn lemonfiber_core::copying::Meter>,
    ) -> Result<(), ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }

    async fn write_files(
        &self,
        _dest: &Path,
        _files: &[(String, String)],
    ) -> Result<(), ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }

    async fn existing(&self, _dir: &Path) -> Result<Vec<Existing>, ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }

    async fn remove(&self, _dir: &Path, _name: &str) -> Result<(), ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }
}

#[async_trait::async_trait]
impl Reader for Unasked {
    async fn read_manifest(&self, _src: &Path) -> Result<Manifest, ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }

    async fn extract(
        &self,
        _src: &Path,
        _targets: &[(String, PathBuf)],
        _meter: std::sync::Arc<dyn lemonfiber_core::copying::Meter>,
    ) -> Result<(), ArchiveFault> {
        Err(ArchiveFault::new("unused"))
    }
}

/// The layout a test reasons about: two directories under a scratch root that
/// nothing here ever touches, because nothing here reaches a real filesystem.
fn layout() -> Paths {
    Paths::rooted(Path::new("/scratch/config"), Path::new("/scratch/data"))
}

/// Over an engine that says nothing runs.
fn ctx(eraser: Arc<Erasing>) -> Ctx {
    over(
        eraser,
        Reporting::holding(&[], Lifecycle::Exited, Health::None),
    )
}

/// The same, over an engine that says what runs.
fn over(eraser: Arc<Erasing>, engine: Reporting) -> Ctx {
    lemonfiber_testing::a_live_context()
        .engine(Arc::new(engine))
        .build()
        // A vault this run never reaches. `Archiving` is where a context holds the
        // layout, and the layout is the whole of what these two commands read from it —
        // so what is beside it answers nothing and is asked nothing.
        .with_archives(Archiving {
            paths: layout(),
            vault: Arc::new(Unasked),
        })
        .with_eraser(eraser)
}

async fn answered(command: Command, eraser: &Arc<Erasing>) -> Stored {
    match dispatch(command, &ctx(Arc::clone(eraser))).await {
        Ok(Outcome::Stored(report)) => report,
        other => unreachable!("the disclosure answers with itself: {other:?}"),
    }
}

/// What is kept, where, and why — the answer to the question an operator has every
/// right to ask of something running on their own machine.
#[tokio::test]
async fn everything_this_machine_keeps_is_named_with_where_it_is_and_why() {
    let eraser = Erasing::willing();
    let report = answered(Command::Stored, &eraser).await;

    assert!(report.kept.len() > 10, "{}", report.kept.len());
    for entry in &report.kept {
        assert!(entry.at.starts_with("/scratch/"), "{entry:?}");
        assert!(
            entry.why.split_whitespace().count() >= 8,
            "{} says nothing an operator could act on",
            entry.what
        );
    }
    assert_eq!(report.removal, Removal::NotAsked);
    assert!(eraser.asked().is_empty(), "a listing removed something");
}

/// The envelope a surface actually reads, rendered here as well as in the crate's
/// own tests — the kind and the serialisation are reached from two compilations of
/// the file that holds them, and have to run in both.
#[tokio::test]
async fn the_answer_carries_its_own_kind_and_serialises_field_for_field() {
    let eraser = Erasing::willing();
    for (command, state) in [
        (Command::Stored, "not-asked"),
        (
            Command::Forget {
                confirm: false,
                unseen: None,
            },
            "unconfirmed",
        ),
    ] {
        let json = dispatch(command, &ctx(Arc::clone(&eraser)))
            .await
            .ok()
            .map(Outcome::envelope)
            .and_then(|envelope| envelope.to_json())
            .unwrap_or_default();

        assert!(json.contains(r#""kind":"stored""#), "{json}");
        assert!(json.contains(&format!(r#""state":"{state}""#)), "{json}");
        assert!(json.contains(r#""secret":true"#), "{json}");
    }
    assert!(
        eraser.asked().is_empty(),
        "neither of those removes anything"
    );
}

/// The library is the absence that would otherwise read as an oversight, so it is
/// named rather than left out.
#[tokio::test]
async fn what_is_not_lemonfibers_is_named_in_the_same_answer() {
    let eraser = Erasing::willing();
    let report = answered(Command::Stored, &eraser).await;

    let said = report
        .beside
        .iter()
        .map(|beside| format!("{} {}", beside.what, beside.why))
        .collect::<Vec<String>>()
        .join(" ");
    assert!(said.contains("library"), "{said}");
    assert!(said.contains("container"), "{said}");
}

/// Nothing goes without the agreement, and what is agreed to is the listing itself
/// rather than a summary of it.
#[tokio::test]
async fn an_unconfirmed_removal_lists_what_would_go_and_takes_nothing() {
    let eraser = Erasing::willing();
    let report = answered(
        Command::Forget {
            confirm: false,
            unseen: None,
        },
        &eraser,
    )
    .await;

    assert_eq!(report.removal, Removal::Unconfirmed);
    assert!(report.kept.len() > 10);
    assert!(eraser.asked().is_empty(), "nothing was agreed to");
}

/// The claim removal rests on: two directories, and everything the layout names
/// under one of them.
#[tokio::test]
async fn a_confirmed_removal_takes_the_two_directories_and_says_which() {
    let eraser = Erasing::willing();
    let report = answered(
        Command::Forget {
            confirm: true,
            unseen: None,
        },
        &eraser,
    )
    .await;

    assert_eq!(
        eraser.asked(),
        vec![
            PathBuf::from("/scratch/config/lemonfiber"),
            PathBuf::from("/scratch/data/lemonfiber"),
        ]
    );
    assert!(
        matches!(&report.removal, Removal::Done { gone, left }
            if gone.len() == 2 && left.is_empty()),
        "{:?}",
        report.removal
    );
}

/// A directory that would not go is named with what the machine said about it.
/// Being told everything was removed and finding one still there is being told
/// something false.
#[tokio::test]
async fn a_directory_that_will_not_go_is_named_rather_than_swallowed() {
    let eraser = Erasing::refusing("permission denied");
    let report = answered(
        Command::Forget {
            confirm: true,
            unseen: None,
        },
        &eraser,
    )
    .await;

    assert!(
        matches!(&report.removal, Removal::Done { gone, left }
            if gone.is_empty()
                && left.len() == 2
                && left.iter().all(|still| still.why == "permission denied")),
        "{:?}",
        report.removal
    );
}

/// A rehearsal changes nothing, which is what it means everywhere else here.
#[tokio::test]
async fn a_rehearsal_reports_what_would_go_and_removes_none_of_it() {
    let eraser = Erasing::willing();
    let report = match dispatch(
        Command::Forget {
            confirm: true,
            unseen: None,
        },
        &ctx(Arc::clone(&eraser)).rehearsing(),
    )
    .await
    {
        Ok(Outcome::Stored(report)) => report,
        other => unreachable!("the disclosure answers with itself: {other:?}"),
    };

    assert_eq!(report.removal, Removal::Unconfirmed);
    assert!(eraser.asked().is_empty(), "a rehearsal removed something");
}

/// A run that cannot say where its own files go is refused rather than answered
/// about a directory it guessed at.
#[tokio::test]
async fn a_run_that_does_not_know_where_its_files_are_is_refused() {
    let bare = lemonfiber_testing::a_live_context().build();

    for command in [
        Command::Stored,
        Command::Forget {
            confirm: true,
            unseen: None,
        },
    ] {
        let refused = dispatch(command, &bare).await;
        assert!(
            refused
                .err()
                .is_some_and(|problem| problem.code.as_str() == "KEPT-1"),
            "a run with nowhere to look answered anyway"
        );
    }
}

/// The stack is held meanwhile, and its lock lies among the settings: they go last, so no
/// other run finds the stack free while its files are still going.
#[tokio::test]
async fn the_directory_the_stacks_lock_lies_in_goes_after_the_other() {
    let eraser = Erasing::willing();
    let files = Arc::new(lemonfiber_fixtures::remembering::Remembering::default());
    let own = lemonfiber_fixtures::scratch::Scratch::named("goes-after");
    let paths = Paths::rooted(&own.join("config"), &own.join("data"));
    let mut ctx = ctx(Arc::clone(&eraser))
        .with_filesystem(Arc::clone(&files) as Arc<dyn lemonfiber_core::ports::FileSystem>)
        .with_archives(Archiving {
            paths: paths.clone(),
            vault: Arc::new(Unasked),
        });
    ctx.settings.env_file = Some(paths.env_file());

    let lock = paths
        .env_file()
        .with_file_name(lemonfiber_core::app::LOCKFILE);

    let forgotten = dispatch(
        Command::Forget {
            confirm: true,
            unseen: None,
        },
        &ctx,
    )
    .await;

    assert!(forgotten.is_ok(), "{forgotten:?}");
    assert_eq!(
        eraser.asked(),
        vec![
            paths.data_dir().to_path_buf(),
            lock.clone(),
            paths.config_dir().to_path_buf(),
        ]
    );
    assert_eq!(files.at(&lock), None);
}

/// What a service wrote goes with everything else, so it is not taken from under one that
/// still runs, and the refusal names which do.
#[tokio::test]
async fn a_removal_is_refused_while_a_service_still_runs_and_takes_nothing() {
    for lifecycle in [Lifecycle::Running, Lifecycle::Paused, Lifecycle::Restarting] {
        let eraser = Erasing::willing();
        let engine = Reporting::holding(&["sonarr", "jellyfin"], lifecycle, Health::None);
        let ctx = over(Arc::clone(&eraser), engine);

        let refused = dispatch(
            Command::Forget {
                confirm: true,
                unseen: None,
            },
            &ctx,
        )
        .await
        .err();

        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(IN_USE),
            "{lifecycle:?}"
        );
        assert!(refused.is_some_and(|problem| problem.summary.contains("jellyfin, sonarr")));
        assert!(eraser.asked().is_empty(), "{lifecycle:?}");
    }
}

#[tokio::test]
async fn a_removal_goes_on_over_a_stopped_stack() {
    let stopped = Reporting::holding(&["sonarr"], Lifecycle::Exited, Health::None);
    let eraser = Erasing::willing();
    let ctx = over(Arc::clone(&eraser), stopped);

    let asked = Command::Forget {
        confirm: true,
        unseen: None,
    };
    let gone = dispatch(asked, &ctx).await;

    assert!(
        matches!(&gone, Ok(Outcome::Stored(report))
            if report.running == Some(Vec::new()) && report.agreement.is_none()),
        "{gone:?}"
    );
    assert_eq!(eraser.asked().len(), 2);
}

/// Where the engine says nothing, a service may still write to what would go. The ordinary yes
/// does not stand for that, and neither does a yes to another listing.
#[tokio::test]
async fn a_silent_engine_refuses_a_removal_that_is_not_agreed_to_by_its_own_name() {
    let eraser = Erasing::willing();
    let ctx = over(Arc::clone(&eraser), Reporting::absent());
    let asked = |confirm, unseen: Option<&str>| Command::Forget {
        confirm,
        unseen: unseen.map(str::to_owned),
    };

    let shown = dispatch(asked(false, None), &ctx).await;
    let Ok(Outcome::Stored(shown)) = shown else {
        unreachable!("the listing answers with itself: {shown:?}")
    };
    assert_eq!(
        (&shown.running, &shown.removal),
        (&None, &Removal::Unconfirmed)
    );
    let name = shown.agreement.unwrap_or_default();

    let refused = dispatch(asked(true, None), &ctx).await.err();
    let Some(refused) = refused else {
        unreachable!("the ordinary yes took what may still be in use")
    };
    assert_eq!(refused.code, USE_UNKNOWN);
    assert!(refused.meaning.contains("lost for good"), "{refused:?}");
    let on = refused.remedies.last().and_then(|one| one.detail.clone());
    assert_eq!(on, Some(format!("lemonfiber forget --unseen {name}")));
    for confirm in [false, true] {
        let refused = dispatch(asked(confirm, Some("another")), &ctx).await.err();
        assert_eq!(refused.map(|why| why.code), Some(ANOTHER_READING));
    }
    assert!(eraser.asked().is_empty());

    let gone = dispatch(asked(false, Some(&name)), &ctx).await;
    assert!(
        matches!(&gone, Ok(Outcome::Stored(report))
            if matches!(report.removal, Removal::Done { .. })),
        "{gone:?}"
    );
    assert_eq!(eraser.asked().len(), 2);
}

/// The yes to a listing is for that listing alone: once a service has files that were not on it, and
/// over another installation, its name is refused and nothing goes.
#[tokio::test]
async fn the_name_of_an_older_or_another_listing_is_refused_and_removes_nothing() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("stored-older");
    let laid = |name: &str| {
        let root = scratch.path().join(name);
        Paths::rooted(&root.join("cfg"), &root.join("share"))
    };
    let (own, other) = (laid("own"), laid("other"));
    let files = own.stack().join("config");
    assert!(std::fs::create_dir_all(files.join("sonarr")).is_ok());
    let eraser = Erasing::willing();
    let at = |paths: &Paths| {
        over(Arc::clone(&eraser), Reporting::absent()).with_archives(Archiving {
            paths: paths.clone(),
            vault: Arc::new(Unasked),
        })
    };
    let asked = |unseen: Option<String>| Command::Forget {
        confirm: false,
        unseen,
    };
    let mut names = Vec::new();
    for paths in [&own, &other] {
        match dispatch(asked(None), &at(paths)).await {
            Ok(Outcome::Stored(shown)) => names.extend(shown.agreement),
            answer => unreachable!("the listing answers with itself: {answer:?}"),
        }
    }
    assert_eq!(names.len(), 2);
    assert!(std::fs::create_dir_all(files.join("radarr")).is_ok());

    for name in names {
        let refused = dispatch(asked(Some(name)), &at(&own)).await.err();
        assert_eq!(refused.map(|why| why.code), Some(ANOTHER_READING));
    }
    let agreed = Command::Forget {
        confirm: true,
        unseen: None,
    };
    let refused = dispatch(agreed, &at(&own)).await.err();
    assert!(
        refused.as_ref().is_some_and(|why| {
            why.code == USE_UNKNOWN && why.meaning.contains("among them: radarr, sonarr")
        }),
        "{refused:?}"
    );
    assert!(eraser.asked().is_empty());
    assert!(files.join("sonarr").exists() && files.join("radarr").exists());
}

/// What the listing calls itself while the engine says nothing.
async fn name_unseen(ctx: &Ctx) -> String {
    let asked = Command::Forget {
        confirm: false,
        unseen: None,
    };
    match dispatch(asked, ctx).await {
        Ok(Outcome::Stored(shown)) => shown.agreement.unwrap_or_default(),
        answer => unreachable!("the listing answers with itself: {answer:?}"),
    }
}

/// The yes to go on without Docker takes nothing from under a service Docker does say runs.
#[tokio::test]
async fn the_listings_own_name_removes_nothing_while_a_service_runs() {
    let eraser = Erasing::willing();
    let silent = over(Arc::clone(&eraser), Reporting::absent());
    let name = name_unseen(&silent).await;
    assert_eq!(name.len(), 8);
    for confirm in [false, true] {
        let running = Reporting::holding(&["sonarr"], Lifecycle::Running, Health::None);
        let asked = Command::Forget {
            confirm,
            unseen: Some(name.clone()),
        };
        let refused = dispatch(asked, &over(Arc::clone(&eraser), running)).await;
        assert_eq!(refused.err().map(|why| why.code), Some(IN_USE));
    }
    assert!(eraser.asked().is_empty());
}

/// A listing whose jobs could not be read is not the one of a machine without any.
#[tokio::test]
async fn a_listing_whose_jobs_could_not_be_read_goes_by_another_name() {
    let mut names = Vec::new();
    for hidden in [false, true] {
        let manager = Hosting::with(Manager::Systemd);
        if hidden {
            manager.hide("it is locked");
        }
        let ctx = over(Erasing::willing(), Reporting::absent())
            .with_hosting(manager as Arc<dyn lemonfiber_core::ports::Host>);
        names.push(name_unseen(&ctx).await);
    }
    assert_ne!(names.first(), names.last());
}

/// A name given for a listing is held to it also where the engine answers after all, in words that
/// are about this listing and without the name that would carry it out.
#[tokio::test]
async fn a_name_that_is_not_the_listings_is_refused_where_the_engine_answers_too() {
    let eraser = Erasing::willing();
    let asked = Command::Forget {
        confirm: true,
        unseen: Some("another".to_owned()),
    };
    let refused = dispatch(asked, &ctx(Arc::clone(&eraser))).await.err();
    let Some(refused) = refused else {
        unreachable!("a name nothing goes by carried a removal")
    };
    assert_eq!(refused.code, ANOTHER_READING);
    assert!(refused.meaning.contains("Nothing was removed."));
    assert!(!refused.meaning.contains("library") && !refused.meaning.contains("drive"));
    let on: Vec<_> = refused.remedies.iter().map(|one| &one.detail).collect();
    assert_eq!(on, [&Some("lemonfiber forget".to_owned())]);
    assert!(eraser.asked().is_empty());
}

/// Everything a service wrote is named with where it is, before anything goes.
#[tokio::test]
async fn each_services_own_files_are_named_with_where_they_lie() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("stored-services");
    let paths = Paths::rooted(&scratch.path().join("cfg"), &scratch.path().join("share"));
    let config = paths.stack().join("config/sonarr");
    let mounts = paths.stack().join("mounts/sonarr");
    for directory in [&config, &mounts, &paths.stack().join("mounts/postgres")] {
        assert!(std::fs::create_dir_all(directory).is_ok());
    }
    let ctx = ctx(Erasing::willing()).with_archives(Archiving {
        paths: paths.clone(),
        vault: Arc::new(Unasked),
    });

    let shown = dispatch(
        Command::Forget {
            confirm: false,
            unseen: None,
        },
        &ctx,
    )
    .await;

    let Ok(Outcome::Stored(report)) = shown else {
        unreachable!("the disclosure answers with itself: {shown:?}")
    };
    let named: Vec<(String, usize)> = report
        .services
        .iter()
        .map(|one| (one.service.clone(), one.at.len()))
        .collect();
    assert_eq!(
        named,
        [("postgres".to_owned(), 1), ("sonarr".to_owned(), 2)]
    );
    assert!(report
        .backup
        .contains(&paths.backups().display().to_string()));
}

/// Once everything is gone nothing here could name a job that stayed, so one that will not come
/// off, and jobs that cannot be read, refuse it before a file goes.
#[tokio::test]
async fn a_removal_is_refused_where_a_job_stays_or_none_can_be_read() {
    let manager = Hosting::with(Manager::Systemd);
    for name in ["boot", "watch"] {
        let held = Held {
            output: Some(layout().hosted().join(format!("{name}.log"))),
            ..Hosting::installed(name, Standing::Running)
        };
        manager.hold(name, held);
    }
    manager.keep_hold("watch", "it is still running");
    let eraser = Erasing::willing();
    let ctx = ctx(Arc::clone(&eraser))
        .with_hosting(Arc::clone(&manager) as Arc<dyn lemonfiber_core::ports::Host>);

    let mut refused = Vec::new();
    for hidden in [false, true] {
        if hidden {
            manager.hide("it is locked");
        }
        match dispatch(
            Command::Forget {
                confirm: true,
                unseen: None,
            },
            &ctx,
        )
        .await
        {
            Err(problem) => refused.push(problem),
            Ok(other) => unreachable!("a job stayed: {other:?}"),
        }
    }

    let said: Vec<_> = refused
        .iter()
        .map(|problem| (problem.code, problem.detail.as_deref().unwrap_or_default()))
        .collect();
    assert!(
        matches!(said.as_slice(), [(JOB_STAYS, stuck), (JOB_STAYS, locked)]
            if stuck.contains("it is still running") && locked.contains("it is locked")),
        "{said:?}"
    );
    assert!(refused
        .first()
        .is_some_and(|problem| problem.meaning.contains("Taken off already: boot.")));
    assert!(eraser.asked().is_empty());
}

/// What lemonfiber made at a server it does not run is named before its only list goes, and again
/// once it went.
#[tokio::test]
async fn what_stays_at_the_operators_own_server_is_named_before_its_list_goes() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("stored-connected");
    let paths = Paths::rooted(&scratch.path().join("cfg"), &scratch.path().join("share"));
    let record = r#"{"service":"jellyfin","mark":"a1b2c3",
        "server":{"id":"4815162342","name":"Living room","version":"12.4"},
        "address":"http://192.168.1.20:8096",
        "account":{"name":"lemonfiber-a1b2c3","id":"ours"},
        "line":{"address":"http://192.168.1.20:8096","port":8096,"tls_port":8920}}"#;
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    assert!(std::fs::write(paths.connected(), record).is_ok());
    let mut ctx = ctx(Erasing::willing()).with_archives(Archiving {
        paths: paths.clone(),
        vault: Arc::new(Unasked),
    });
    ctx.settings.env_file = Some(paths.env_file());

    for confirm in [false, true] {
        let answer = dispatch(
            Command::Forget {
                confirm,
                unseen: None,
            },
            &ctx,
        )
        .await;
        let Ok(Outcome::Stored(report)) = answer else {
            unreachable!("the disclosure answers with itself: {answer:?}")
        };
        assert_eq!(matches!(report.removal, Removal::Done { .. }), confirm);
        let said = report.elsewhere.map(|left| left.what).unwrap_or_default();
        assert!(said.contains("lemonfiber-a1b2c3"), "{said}");
    }
}
