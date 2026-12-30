use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::support::Reporting;

use super::{
    backup, capture, existing as capture_existing, Hands, Report, Stamp, Taking, STILL_RUNNING,
};
use crate::app::fixtures::{archiving, keeping, paths, unkept, FakeArchive};
use crate::app::Ctx;
use crate::archive::{Fault, Space};
use crate::backup::{Existing, Grounds, Retention, Scope};
use crate::error::codes::backup::{
    NOTHING_TO_KEEP, NOT_MEASURED, NOT_READ, NOT_WRITTEN, NOWHERE_TO_KEEP, NO_ROOM,
};
use crate::instant::Instant;
use crate::ports::docker::{Health, Lifecycle};

mod held;

/// `plan` captured into `archive` as `taking` says.
async fn captured(
    archive: &Arc<FakeArchive>,
    plan: crate::backup::Plan,
    taking: Taking<'_>,
) -> Result<Report, Box<crate::error::Problem>> {
    let engine = Handing::willing();
    let hands = Hands {
        engine: engine.as_ref(),
        project: "lemonfiber",
    };
    let stamp = Stamp {
        product_version: "0.3.0",
        at: Instant::from_seconds(1_785_369_600),
        data_root: "/srv/media",
        releases: &[],
    };
    let archives = archiving(archive);
    capture(&archives, &hands, plan, stamp, taking, &unkept()).await
}

async fn capturing(archive: &Arc<FakeArchive>) -> Result<Report, Box<crate::error::Problem>> {
    captured(
        archive,
        crate::backup::plan(&Grounds::carried(&paths()), &Scope::WholeStack, &[]),
        Taking::of(Retention::keeping(2), false),
    )
    .await
}

/// The same capture, said rather than taken.
async fn rehearsing(
    archive: &Arc<FakeArchive>,
    retention: Retention,
) -> Result<Report, Box<crate::error::Problem>> {
    captured(
        archive,
        crate::backup::plan(&Grounds::carried(&paths()), &Scope::WholeStack, &[]),
        Taking::of(retention, true),
    )
    .await
}

/// A whole-stack archive on disk, named as a capture would name it, taken at
/// the given time.
fn full(at: Instant) -> Existing {
    Existing {
        name: format!("lemonfiber-full-{at}.tar.gz"),
        created_at: at,
    }
}

/// A single-service archive on disk, for `service`, taken at the given time.
fn service(service: &str, at: Instant) -> Existing {
    Existing {
        name: format!("lemonfiber-{service}-{at}.tar.gz"),
        created_at: at,
    }
}

/// The name a whole-stack capture at the stamp `capturing` uses is written
/// under — the fresh archive retention must never prune.
const FRESH: &str = "lemonfiber-full-1785369600.tar.gz";

#[tokio::test]
async fn a_rehearsed_capture_names_the_archive_and_writes_nothing() {
    // The whole of the claim: the destination, the size and what retention would
    // drop are all settled before the write, so the report is the real one and the
    // archive directory is untouched.
    let archive = Arc::new(FakeArchive::keeping_backups(&[
        (
            "lemonfiber-full-1782864000.tar.gz",
            Instant::from_seconds(1_782_864_000),
        ),
        (
            "lemonfiber-full-1782950400.tar.gz",
            Instant::from_seconds(1_782_950_400),
        ),
    ]));
    let report = rehearsing(&archive, Retention::keeping(1))
        .await
        .map_err(|problem| *problem);

    assert_eq!(
        report
            .as_ref()
            .ok()
            .map(|report| (report.rehearsed, report.path.clone())),
        Some((true, paths().backups().join(FRESH)))
    );
    assert_eq!(
        report.map(|report| report.pruned),
        Ok(vec!["lemonfiber-full-1782864000.tar.gz".to_owned()]),
        "a rehearsal that only counted them would not say which is about to go"
    );
    assert!(archive.writes().is_empty(), "the archive was written");
    assert!(archive.removes().is_empty(), "an older archive was pruned");
}

#[tokio::test]
async fn a_capture_writes_the_archive_under_the_backups_directory_and_reports_it() {
    let archive = Arc::new(FakeArchive::roomy());
    let report = capturing(&archive).await;

    // The archive lands under the backups directory, named for the scope and
    // the instant in whole seconds; the report is sensitive.
    assert_eq!(
        report.map(|report| (report.path, report.sensitive, report.pruned)),
        Ok((
            PathBuf::from(format!("/data/lemonfiber/backups/{FRESH}")),
            true,
            Vec::new()
        ))
    );
    assert_eq!(archive.writes().len(), 1, "the archive was written once");
}

#[tokio::test]
async fn a_single_service_capture_is_named_for_its_service() {
    let archive = Arc::new(FakeArchive::roomy());
    let report = captured(
        &archive,
        crate::backup::plan(
            &Grounds::carried(&paths()),
            &Scope::Service {
                name: "sonarr".to_owned(),
            },
            &[],
        ),
        Taking::of(Retention::keeping(2), false),
    )
    .await
    .map_err(|problem| *problem);
    assert_eq!(
        report.map(|report| report.path),
        Ok(PathBuf::from(
            "/data/lemonfiber/backups/lemonfiber-sonarr-1785369600.tar.gz"
        ))
    );
}

#[tokio::test]
async fn a_capture_prunes_the_oldest_backups_past_the_keep_count() {
    let archive = Arc::new(FakeArchive {
        existing: Ok(vec![
            full(Instant::from_seconds(1_782_950_400)),
            full(Instant::from_seconds(1_782_864_000)),
            full(Instant::from_seconds(1_783_036_800)),
        ]),
        ..FakeArchive::roomy()
    });
    let report = capturing(&archive).await;
    // Keeping two of three prunes only the eldest, whatever order it was listed.
    assert_eq!(
        report.map(|report| report.pruned),
        Ok(vec!["lemonfiber-full-1782864000.tar.gz".to_owned()])
    );
    assert_eq!(
        archive.removes(),
        vec!["lemonfiber-full-1782864000.tar.gz".to_owned()]
    );
}

/// An archive a removal noted stays beyond the count, and so does every other while what
/// was noted cannot be read.
#[tokio::test]
async fn an_archive_noted_before_a_removal_is_passed_over_and_an_unread_note_prunes_nothing() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("spared");
    let layout = crate::config::paths::Paths::rooted(scratch.path(), scratch.path());
    let dir = layout.backups();
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let archive = Arc::new(FakeArchive {
        existing: Ok(vec![
            full(Instant::from_seconds(1)),
            full(Instant::from_seconds(2)),
            full(Instant::from_seconds(3)),
        ]),
        ..FakeArchive::roomy()
    });
    let pruned = || async {
        super::surplus(
            &dir,
            super::Taking::of(Retention::keeping(1), true),
            &Scope::WholeStack,
            FRESH,
            archive.as_ref(),
        )
        .await
    };
    for _ in 0..2 {
        assert!(super::spared::note(&dir, "lemonfiber-full-1.tar.gz").is_ok());
    }
    assert_eq!(
        std::fs::read_to_string(dir.join(super::spared::NOTED)).ok(),
        Some("lemonfiber-full-1.tar.gz\n".to_owned())
    );
    assert_eq!(pruned().await, ["lemonfiber-full-2.tar.gz"]);

    super::spared::settled(&dir);
    assert!(std::fs::create_dir(dir.join(super::spared::NOTED)).is_ok());
    assert_eq!(pruned().await, Vec::<String>::new());
    assert!(super::spared::note(&dir, "lemonfiber-full-1.tar.gz").is_err());
}

#[tokio::test]
async fn retention_keeps_each_scope_on_its_own_count() {
    // A whole-stack capture prunes only whole-stack archives; a single service's
    // targeted backup is not swept away because later whole-stack ones are newer.
    let archive = Arc::new(FakeArchive {
        existing: Ok(vec![
            full(Instant::from_seconds(1_782_864_000)),
            service("sonarr", Instant::from_seconds(1_782_950_400)),
            full(Instant::from_seconds(1_785_283_200)),
        ]),
        ..FakeArchive::roomy()
    });
    let report = captured(
        &archive,
        crate::backup::plan(&Grounds::carried(&paths()), &Scope::WholeStack, &[]),
        Taking::of(Retention::keeping(1), false),
    )
    .await
    .map_err(|problem| *problem);
    // Keep one whole-stack of the two older ones (plus the fresh one), and never
    // the curator's archive, which belongs to a different scope's count.
    assert_eq!(
        report.map(|report| report.pruned),
        Ok(vec!["lemonfiber-full-1782864000.tar.gz".to_owned()])
    );
}

#[tokio::test]
async fn the_archive_just_written_is_never_pruned() {
    // A clock running behind could stamp the fresh archive older than the ones
    // already there; retention must still keep it, so the guard excludes it by
    // name whatever its recorded time.
    let archive = Arc::new(FakeArchive {
        existing: Ok(vec![
            Existing {
                name: FRESH.to_owned(),
                created_at: Instant::from_seconds(946_684_800),
            },
            full(Instant::from_seconds(1_785_283_200)),
        ]),
        ..FakeArchive::roomy()
    });
    // Keeping one of two would prune the eldest — which the skewed stamp makes
    // the fresh archive — so the guard, not the count, is what saves it.
    let report = captured(
        &archive,
        crate::backup::plan(&Grounds::carried(&paths()), &Scope::WholeStack, &[]),
        Taking::of(Retention::keeping(1), false),
    )
    .await
    .map_err(|problem| *problem);
    assert_eq!(
        report.map(|report| report.pruned),
        Ok(Vec::new()),
        "the freshest capture is kept even when its stamp sorts oldest"
    );
    assert!(
        !archive.removes().contains(&FRESH.to_owned()),
        "the archive just written was never removed"
    );
}

#[tokio::test]
async fn a_capture_that_would_not_fit_is_refused_before_writing() {
    let archive = Arc::new(FakeArchive {
        space: Ok(Space {
            needed: 1_000,
            available: 500,
        }),
        ..FakeArchive::roomy()
    });
    let refusal = capturing(&archive).await.err().map(|problem| problem.code);
    assert_eq!(refusal, Some(NO_ROOM));
    assert!(archive.writes().is_empty(), "nothing was written");
}

#[tokio::test]
async fn a_capture_whose_room_cannot_be_measured_is_refused() {
    let archive = Arc::new(FakeArchive {
        space: Err(Fault::new("no such volume")),
        ..FakeArchive::roomy()
    });
    let refusal = capturing(&archive).await.err().map(|problem| problem.code);
    assert_eq!(refusal, Some(NOT_MEASURED));
    assert!(archive.writes().is_empty());
}

#[tokio::test]
async fn a_capture_whose_archive_cannot_be_written_is_reported() {
    let archive = Arc::new(FakeArchive {
        write: Err(Fault::new("read-only filesystem")),
        ..FakeArchive::roomy()
    });
    let refusal = capturing(&archive).await.err().map(|problem| problem.code);
    assert_eq!(refusal, Some(NOT_WRITTEN));
}

#[tokio::test]
async fn a_capture_still_succeeds_when_the_older_backups_cannot_be_listed() {
    // Retention is best-effort: an unreadable backups directory leaves the
    // pruning for next time, it does not undo a capture that has succeeded.
    let archive = Arc::new(FakeArchive {
        existing: Err(Fault::new("permission denied")),
        ..FakeArchive::roomy()
    });
    let report = capturing(&archive).await;
    assert_eq!(report.map(|report| report.pruned), Ok(Vec::new()));
    assert!(archive.removes().is_empty());
}

#[tokio::test]
async fn an_old_backup_that_will_not_delete_is_left_and_the_capture_still_succeeds() {
    let archive = Arc::new(FakeArchive {
        existing: Ok(vec![
            full(Instant::from_seconds(1_782_864_000)),
            full(Instant::from_seconds(1_782_950_400)),
        ]),
        remove: Err(Fault::new("busy")),
        ..FakeArchive::roomy()
    });
    // Keeping one of two prunes the eldest, but the delete failed, so the report
    // names nothing pruned even though the removal was attempted.
    let report = captured(
        &archive,
        crate::backup::plan(&Grounds::carried(&paths()), &Scope::WholeStack, &[]),
        Taking::of(Retention::keeping(1), false),
    )
    .await
    .map_err(|problem| *problem);
    assert_eq!(
        report.map(|report| report.pruned),
        Ok(Vec::new()),
        "a failed delete is not reported as pruned"
    );
    assert_eq!(
        archive.removes(),
        vec!["lemonfiber-full-1782864000.tar.gz".to_owned()],
        "it was attempted"
    );
}

/// A run whose engine answers and reports nothing running.
fn stopped() -> Ctx {
    crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            &["sonarr"],
            Lifecycle::Exited,
            Health::None,
        )))
        .build()
}

/// The same run, keeping its archives through `vault`.
fn a_stopped_run(vault: &Arc<FakeArchive>) -> Ctx {
    keeping(stopped(), vault)
}

#[tokio::test]
async fn a_run_with_nowhere_to_keep_an_archive_refuses_rather_than_guessing_a_path() {
    let refusal = backup(&stopped(), None)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(NOWHERE_TO_KEEP));
}

#[tokio::test]
async fn a_capture_of_the_whole_stack_lands_in_the_backups_directory() {
    let vault = Arc::new(FakeArchive::roomy());
    let report = backup(&a_stopped_run(&vault), None)
        .await
        .map_err(|problem| problem.code);
    assert_eq!(report.map(|report| report.scope), Ok(Scope::WholeStack));
    let written = vault.writes();
    assert_eq!(written.len(), 1, "one archive was written");
    assert!(
        written
            .first()
            .is_some_and(|path| path.starts_with("/data/lemonfiber/backups")),
        "{written:?}"
    );
}

#[tokio::test]
async fn a_capture_of_one_service_records_that_scope() {
    let vault = Arc::new(FakeArchive::roomy());
    let report = backup(&a_stopped_run(&vault), Some("sonarr".to_owned()))
        .await
        .map_err(|problem| problem.code);
    assert_eq!(
        report.map(|report| report.scope),
        Ok(Scope::Service {
            name: "sonarr".to_owned()
        })
    );
}

/// The directory every service of the test context's stack keeps its configuration in.
fn services(ctx: &Ctx) -> PathBuf {
    crate::app::project::directory(ctx)
        .map(|project| project.join("config"))
        .unwrap_or_default()
}

/// The mount tree of `service` in the test context's stack.
fn mounted(ctx: &Ctx, service: &str) -> PathBuf {
    services(ctx).with_file_name("mounts").join(service)
}

#[tokio::test]
async fn a_capture_of_one_service_with_no_file_is_refused_and_writes_nothing() {
    let ctx = stopped();
    let empty = Arc::new(FakeArchive {
        empty: vec![services(&ctx).join("sonarr")],
        absent: vec![mounted(&ctx, "sonarr")],
        ..FakeArchive::roomy()
    });
    for name in ["sonarr", "../sonarr", "Sonarr", ""] {
        let refused = backup(&keeping(ctx.clone(), &empty), Some(name.to_owned())).await;
        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(NOTHING_TO_KEEP),
            "{name:?}"
        );
    }
    assert!(empty.writes().is_empty());
}

#[tokio::test]
async fn a_capture_of_the_whole_stack_names_what_was_not_there_and_is_refused_where_nothing_was() {
    let ctx = stopped();
    let services = services(&ctx);
    let part = Arc::new(FakeArchive {
        empty: vec![services.clone()],
        ..FakeArchive::roomy()
    });
    let report = backup(&keeping(ctx.clone(), &part), None)
        .await
        .map_err(|problem| problem.code);
    assert_eq!(
        report.map(|report| report.missing),
        Ok(vec!["service configuration".to_owned()])
    );

    let grounds = crate::backup::Grounds::of(&ctx, &paths());
    let none = Arc::new(FakeArchive {
        empty: crate::backup::plan(&grounds, &Scope::WholeStack, &[])
            .items
            .into_iter()
            .map(|item| item.source)
            .collect(),
        ..FakeArchive::roomy()
    });
    let refused = backup(&keeping(ctx, &none), None).await;
    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(NOTHING_TO_KEEP)
    );
    assert!(none.writes().is_empty());
}

#[tokio::test]
async fn a_service_that_has_run_and_whose_directory_is_not_there_refuses_each_capture_of_it() {
    let ctx = stopped();
    let gone = services(&ctx).join("sonarr");
    let vault = Arc::new(FakeArchive {
        absent: vec![gone.clone()],
        ..FakeArchive::roomy()
    });
    for service in [Some("sonarr".to_owned()), None] {
        let refused = backup(&keeping(ctx.clone(), &vault), service.clone())
            .await
            .err();
        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(NOT_READ),
            "{service:?}"
        );
        let said = format!("{refused:?}");
        assert!(said.contains(&gone.display().to_string()), "{said}");
    }
    assert!(vault.writes().is_empty());
}

#[tokio::test]
async fn a_service_that_holds_nothing_is_named_beside_those_that_hold_files() {
    let ctx = stopped();
    let services = services(&ctx);
    let vault = Arc::new(FakeArchive {
        empty: vec![services.join("radarr")],
        absent: vec![services.join("lidarr")],
        ..FakeArchive::roomy()
    });
    let report = backup(&keeping(ctx, &vault), None)
        .await
        .map_err(|problem| problem.code);
    assert_eq!(
        report.map(|report| report.missing),
        Ok(vec!["radarr configuration".to_owned()])
    );
}

#[test]
fn each_reason_files_are_not_there_gives_a_way_out_of_its_own() {
    use crate::backup::{Item, Part, Ran};
    let told = |service: Option<&str>, ran: Ran| {
        let one = Part {
            item: Item {
                source: PathBuf::from("/data/config/sonarr"),
                archive_path: "services/sonarr".to_owned(),
                label: "sonarr configuration".to_owned(),
                left_out: Vec::new(),
            },
            service: service.map(str::to_owned),
            ran: None,
        };
        let problem = super::unread::gone(&one, &ran, &[(&one, &ran)]);
        assert_eq!(problem.code, NOT_READ);
        problem
            .remedies
            .into_iter()
            .map(|way| format!("{} {}", way.action, way.detail.unwrap_or_default()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let contained = |recorded| Ran::Contained {
        id: "4f53cda18c2b".to_owned(),
        recorded,
    };
    let start = "lemonfiber up --service sonarr";

    let recorded = told(Some("sonarr"), Ran::Recorded);
    assert!(recorded.contains(start), "{recorded}");
    assert!(recorded.contains("lemonfiber switch"), "{recorded}");

    let held = told(Some("sonarr"), contained(false));
    for way in [
        "put them back",
        start,
        "begins anew",
        "docker rm 4f53cda18c2b",
    ] {
        assert!(held.contains(way), "{way}: {held}");
    }
    let running = told(Some("sonarr"), contained(true));
    assert!(!running.contains("docker rm"), "{running}");

    let theirs = told(None, Ran::Theirs);
    assert!(theirs.contains("from its own setup"), "{theirs}");
    assert!(!theirs.contains("lemonfiber up"), "{theirs}");
}

#[tokio::test]
async fn a_service_that_never_ran_and_has_no_directory_leaves_nothing_to_copy() {
    let ctx = stopped();
    let vault = Arc::new(FakeArchive {
        absent: vec![services(&ctx).join("lidarr"), mounted(&ctx, "lidarr")],
        ..FakeArchive::roomy()
    });
    let refused = backup(&keeping(ctx, &vault), Some("lidarr".to_owned())).await;
    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(NOTHING_TO_KEEP)
    );
}

#[tokio::test]
async fn finding_nothing_where_the_engine_will_not_say_what_ran_proves_nothing() {
    let ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::absent()))
        .build();
    let vault = Arc::new(FakeArchive {
        absent: vec![services(&ctx).join("sonarr")],
        ..FakeArchive::roomy()
    });
    let ctx = keeping(ctx, &vault);
    let claim = crate::app::engine::claimed(&ctx, "uninstall").await;
    let refused = match &claim {
        Ok(claim) => super::behind(&ctx, claim, Some("sonarr".to_owned())).await,
        Err(_) => unreachable!("nothing holds the stack"),
    };
    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(STILL_RUNNING)
    );
}

#[tokio::test]
async fn what_the_last_start_ran_and_mounts_its_own_directory_has_run() {
    let scratch = crate::app::fixtures::scratch("backup-started");
    let project = scratch.path().join("stack");
    assert!(std::fs::create_dir_all(&project).is_ok());
    let ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            &["radarr", "somebody-elses"],
            Lifecycle::Exited,
            Health::None,
        )))
        .over(crate::stack::Source::External(Box::leak(
            project.clone().into_boxed_path(),
        )))
        .build();
    let known = ["radarr", "sonarr"].map(str::to_owned).into();
    let ran = |started: Option<std::collections::BTreeMap<String, crate::backup::Ran>>| {
        started.unwrap_or_default().into_keys().collect::<Vec<_>>()
    };
    let entry = |name: &str, profile: &str, from: &str, scale: &str| {
        format!(
            "  {name}:\n    profiles: [{profile}]\n    volumes: ['./config/{from}:/config']\n{scale}"
        )
    };
    let text = [
        "services:\n".to_owned(),
        entry("sonarr", "tv", "sonarr", ""),
        entry("lidarr", "music", "lidarr", ""),
        entry("sonarr-adapter", "tv", "sonarr", ""),
        entry("recyclarr", "tv", "recyclarr", "    scale: 0\n"),
    ]
    .concat();
    assert!(std::fs::write(project.join(crate::project::FILE), text).is_ok());

    assert_eq!(ran(super::started(&ctx, &known).await), ["radarr"]);

    assert!(std::fs::write(project.join(".env"), "COMPOSE_PROFILES=tv\n").is_ok());
    assert_eq!(
        ran(super::started(&ctx, &known).await),
        ["radarr", "sonarr"]
    );
}

#[tokio::test]
async fn a_capture_whose_sources_cannot_be_read_is_refused() {
    let archive = Arc::new(FakeArchive {
        unread: Some(Fault::new("permission denied")),
        ..FakeArchive::roomy()
    });
    let refusal = capturing(&archive).await.err().map(|problem| problem.code);
    assert_eq!(refusal, Some(NOT_READ));
    assert!(archive.writes().is_empty());
}

#[tokio::test]
async fn a_capture_is_refused_while_the_services_may_be_writing() {
    // A copy of a live database is the corruption a backup exists to prevent, so
    // a browser cannot ask for the capture a shell is not allowed either.
    let vault = Arc::new(FakeArchive::roomy());
    let running = crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            &["sonarr"],
            Lifecycle::Running,
            Health::Healthy,
        )))
        .build();
    let refusal = backup(&keeping(running, &vault), None)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(STILL_RUNNING));
    assert!(vault.writes().is_empty(), "nothing was written");
}

/// A machine whose *other* setup — not lemonfiber's — is in the given state.
///
/// The project matters as much as the lifecycle here: a capture taken before a
/// takeover has to prove that setup still, and lemonfiber's own project is one
/// nothing runs under yet.
fn theirs(lifecycle: Lifecycle) -> Ctx {
    crate::test_support::a_context()
        .engine(Arc::new(
            Reporting::holding(&["sonarr"], lifecycle, Health::None).belonging_to("media"),
        ))
        .build()
}

/// The trees a setup being taken over keeps its data in.
fn trees() -> Vec<String> {
    vec!["/srv/their-media".to_owned()]
}

#[tokio::test]
async fn a_capture_before_a_takeover_records_the_setup_and_the_trees_it_covers() {
    let vault = Arc::new(FakeArchive::roomy());
    let ctx = keeping(theirs(Lifecycle::Exited), &vault);
    let report = capture_existing(&ctx, "media", &trees())
        .await
        .map_err(|problem| problem.code);

    assert_eq!(
        report.as_ref().map(|report| report.scope.clone()),
        Ok(Scope::existing("media", &trees()))
    );
    // Named for the project, so taking over two setups in turn does not leave the
    // second capture pruning the first.
    assert!(
        report.is_ok_and(|report| report
            .path
            .to_string_lossy()
            .contains("lemonfiber-existing-media-")),
        "the archive is not named for the setup it holds"
    );
}

/// The proof is about *their* project, so their running setup refuses the capture.
#[tokio::test]
async fn a_capture_before_a_takeover_is_refused_while_that_setup_is_still_running() {
    let vault = Arc::new(FakeArchive::roomy());
    let ctx = keeping(theirs(Lifecycle::Running), &vault);
    let refusal = capture_existing(&ctx, "media", &trees())
        .await
        .err()
        .map(|problem| problem.code);

    assert_eq!(refusal, Some(STILL_RUNNING));
    assert!(vault.writes().is_empty(), "it captured a live database");
}

/// And it is *only* about their project: lemonfiber's own containers running says
/// nothing about whether the setup being captured is writing to its databases.
#[tokio::test]
async fn a_capture_before_a_takeover_does_not_ask_about_lemonfibers_own_project() {
    let vault = Arc::new(FakeArchive::roomy());
    let mixed = crate::test_support::a_context()
        .engine(Arc::new(
            Reporting::holding(&["sonarr"], Lifecycle::Running, Health::None).alongside(
                Reporting::holding(&["radarr"], Lifecycle::Exited, Health::None)
                    .belonging_to("media"),
            ),
        ))
        .build();

    let report = capture_existing(&keeping(mixed, &vault), "media", &trees()).await;
    assert!(report.is_ok(), "{report:?}");
}

#[tokio::test]
async fn a_capture_before_a_takeover_with_nowhere_to_keep_it_refuses_rather_than_guessing() {
    let refusal = capture_existing(&theirs(Lifecycle::Exited), "media", &trees())
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(NOWHERE_TO_KEEP));
}

#[test]
fn what_an_installed_plugins_service_rebuilds_is_read_as_that_service_and_the_path() {
    let env = crate::test_support::env_without_password("backup-rebuilt");
    let mut placed = crate::test_support::a_placed("komga", &[], None);
    placed.fields.rebuilt = vec!["cache".to_owned(), "logs".to_owned()];
    let mut register = crate::plugin::Register::empty();
    assert!(register
        .record(crate::test_support::an_installed("komga", vec![placed]))
        .is_ok());
    assert!(std::fs::write(
        env.with_file_name(crate::config::paths::PLUGINS),
        register.to_json().unwrap_or_default()
    )
    .is_ok());
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .build();

    let rebuilt = super::rebuilt(&super::known(&ctx));

    assert_eq!(
        rebuilt,
        vec![
            ("komga".to_owned(), "cache".to_owned()),
            ("komga".to_owned(), "logs".to_owned()),
        ]
    );
}
