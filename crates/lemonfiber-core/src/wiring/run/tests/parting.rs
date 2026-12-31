//! A choice of filler stops the part it passes over, journalled before the choice, and
//! undoing it starts that part again.

use std::sync::Arc;

use lemonfiber_fixtures::support::{Recording, Reporting};

use super::{agreed, ctx, fill, FILLS_KEY};
use crate::journal::{Action, Kind};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::Output;

/// A context whose engine answers every command with `status`, and what it was handed.
pub(super) fn engine(named: &str, status: i32) -> (crate::app::Ctx, Arc<Recording>) {
    let (mut ctx, _) = ctx(named);
    let runner = Arc::new(Recording::answering(Ok(Output {
        status: Some(status),
        stdout: String::new(),
        stderr: "busy".to_owned(),
    })));
    ctx.seams.runner = runner.clone();
    (ctx, runner)
}

/// Whether the engine was handed `verb` aimed at `service`.
fn handed(runner: &Recording, verb: &str, service: &str) -> bool {
    runner.seen().iter().any(|argv| {
        argv.iter().any(|word| word == verb) && argv.last().is_some_and(|last| last == service)
    })
}

#[tokio::test]
async fn a_choice_stops_the_part_it_passes_over_journalled_before_the_choice() {
    let (ctx, runner) = engine("parted", 0);

    let report = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await.ok();

    assert_eq!(
        report
            .as_ref()
            .map(|report| (report.substitution.stops.clone(), report.unran.len())),
        Some((vec!["prowlarr".to_owned()], 0))
    );
    assert!(handed(&runner, "stop", "prowlarr"));
    let changes = crate::app::recover::journal_at(
        &crate::app::targets::layout(&ctx)
            .map(|paths| paths.journal())
            .unwrap_or_default(),
    )
    .map(|journal| journal.changes().to_vec())
    .unwrap_or_default();
    assert!(matches!(
        changes.first().map(|change| &change.kind),
        Some(Kind::Ran { service, running: false }) if service == "prowlarr"
    ));

    let stamp = changes.first().map(|change| change.at).unwrap_or_default();
    let back = crate::app::putting_back::undo(
        &ctx,
        Some(stamp),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await
    .ok();

    assert!(
        back.is_some_and(|back| back.reversed.iter().any(|undo| matches!(
            &undo.action,
            Action::Run { service, running: true } if service == "prowlarr"
        )))
    );
    assert!(handed(&runner, "up", "prowlarr"));
}

/// Every command the engine was handed that brings services up.
fn brought_up(runner: &Recording) -> Vec<Vec<String>> {
    runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "up"))
        .collect()
}

#[tokio::test]
async fn a_choice_stops_the_fence_of_the_part_it_passes_over_and_brings_up_what_still_runs() {
    let (mut ctx, runner) = engine("rejoined", 0);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["prowlarr", "prowlarr-fence", "sonarr"],
        Lifecycle::Running,
        Health::Healthy,
    ));

    let report = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await.ok();

    assert!(report.is_some_and(|report| report.applied && report.unran.is_empty()));
    assert!(handed(&runner, "stop", "prowlarr"));
    assert!(handed(&runner, "stop", "prowlarr-fence"));
    let up = brought_up(&runner);
    assert!(up
        .iter()
        .any(|argv| argv.iter().any(|word| word == "sonarr")));
    assert!(!up.iter().any(|argv| argv
        .iter()
        .any(|word| word == "prowlarr" || word == "prowlarr-fence")));
}

#[tokio::test]
async fn what_still_runs_and_the_engine_would_not_bring_up_is_named() {
    let (mut ctx, _) = engine("unrejoined", 1);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["sonarr"],
        Lifecycle::Running,
        Health::Healthy,
    ));

    let report = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await.ok();

    assert!(report.is_some_and(
        |report| report.applied && report.unran.iter().any(|one| one.service == "sonarr")
    ));
}

#[tokio::test]
async fn a_part_the_engine_will_not_stop_is_named_and_the_choice_stands() {
    let (ctx, _) = engine("unparted", 1);

    let report = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await.ok();

    assert!(report.is_some_and(|report| report.applied
        && report.unran.iter().any(|one| one.service == "prowlarr"
            && one.because.why() == "the container engine refused: busy")));
}

#[tokio::test]
async fn choosing_the_part_back_starts_it_again() {
    let (mut ctx, runner) = engine("chosen-back", 0);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["prowlarr"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    let _ = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;

    let back = agreed(&ctx, fill("indexer.search", "prowlarr")).await.ok();

    assert_eq!(
        back.map(|back| (back.substitution.starts, back.substitution.stops)),
        Some((vec!["prowlarr".to_owned()], vec!["nzbhydra2".to_owned()]))
    );
    assert!(handed(&runner, "up", "prowlarr"));
}

#[tokio::test(start_paused = true)]
async fn a_part_chosen_back_that_never_becomes_healthy_is_named_with_why() {
    let (mut ctx, _) = engine("chosen-back-unhealthy", 0);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["prowlarr"],
        Lifecycle::Running,
        Health::Unhealthy,
    ));
    let _ = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;

    let back = agreed(&ctx, fill("indexer.search", "prowlarr")).await.ok();

    let unhealthy = format!(
        "it did not become healthy within {} seconds",
        crate::patience::RESTART.longest().as_secs()
    );
    assert!(back.is_some_and(|back| back
        .unran
        .iter()
        .any(|one| one.service == "prowlarr" && one.because.why().starts_with(&unhealthy))));
}

#[tokio::test(start_paused = true)]
async fn a_part_chosen_back_the_engine_will_not_start_is_named_once_and_not_waited_on() {
    let (ctx, _) = engine("chosen-back-refused", 1);
    let _ = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;

    let back = agreed(&ctx, fill("indexer.search", "prowlarr")).await.ok();

    assert_eq!(
        back.map(|back| back
            .unran
            .into_iter()
            .filter(|one| one.service == "prowlarr")
            .map(|one| one.because.why())
            .collect::<Vec<_>>()),
        Some(vec!["the container engine refused: busy".to_owned()])
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_part_the_reversal_may_not_start_is_left_named() {
    let (ctx, runner) = engine("unstarted", 0);
    let _ = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let elsewhere = stack.with_file_name("elsewhere.yml");
    let _ = std::fs::create_dir_all(&stack);
    let _ = std::fs::write(&elsewhere, "services: {}\n");
    let _ = std::fs::remove_file(stack.join(crate::project::FILE));
    let _ = std::os::unix::fs::symlink(&elsewhere, stack.join(crate::project::FILE));
    let stamp = crate::app::recover::journal_at(
        &crate::app::targets::layout(&ctx)
            .map(|paths| paths.journal())
            .unwrap_or_default(),
    )
    .ok()
    .and_then(|journal| journal.changes().first().map(|change| change.at))
    .unwrap_or_default();

    let back = crate::app::putting_back::undo(
        &ctx,
        Some(stamp),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await
    .ok();

    assert!(back.is_some_and(|back| back.left.iter().any(|left| left.target == "prowlarr")));
    assert!(!handed(&runner, "up", "prowlarr"));
}

#[tokio::test]
async fn a_part_no_engine_could_be_run_for_is_named_with_why() {
    let (mut ctx, _) = ctx("no-engine");
    ctx.seams.runner = Arc::new(Recording::answering(Err(
        crate::ports::process::Failure::NotFound {
            program: "docker".to_owned(),
        },
    )));

    let report = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await.ok();

    assert!(report.is_some_and(|report| report
        .unran
        .iter()
        .any(|one| one.service == "prowlarr" && one.because.why() == "docker was not found")));
}

/// A choice of what fills `capability` that stops the renderer the core minted a key for.
fn stopping_the_renderer(capability: &str, stops: &[&str]) -> crate::wiring::Substitution {
    crate::wiring::Substitution {
        capability: capability.to_owned(),
        was: Some("grafana-adapter".to_owned()),
        now: "perses-adapter".to_owned(),
        asked_by: vec![crate::PRODUCT.to_owned()],
        along: Vec::new(),
        leaves_unfilled: Vec::new(),
        stops_called: Vec::new(),
        starts_called: Vec::new(),
        stops: stops.iter().map(|one| (*one).to_owned()).collect(),
        starts: Vec::new(),
        leaves_behind: Vec::new(),
        setting: format!("{capability}=perses-adapter"),
        why: None,
    }
}

#[test]
fn the_key_of_the_renderer_a_choice_stops_is_taken_back_and_no_other() {
    let (ctx, at) = ctx("renderer-key");
    let record = at
        .join("config")
        .join(crate::config::paths::METRICS_RENDERER);
    let kept = || {
        std::fs::read(&record)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|kept| kept.get("key")?.as_str().map(str::to_owned))
    };
    crate::test_support::letting::renderer_keyed(&record, "grafana-adapter");
    assert_eq!(kept(), Some("digest".to_owned()));

    let elsewhere = stopping_the_renderer("status.watch", &["grafana-adapter"]);
    assert!(super::super::key_taken_back(&ctx, &elsewhere).is_ok());
    assert_eq!(kept(), Some("digest".to_owned()));
    let another = stopping_the_renderer("metrics.render", &["perses-adapter"]);
    assert!(super::super::key_taken_back(&ctx, &another).is_ok());
    assert_eq!(kept(), Some("digest".to_owned()));
    let its = stopping_the_renderer("metrics.render", &["grafana", "grafana-adapter"]);
    assert!(super::super::key_taken_back(&ctx, &its).is_ok());
    assert_eq!(kept(), None);
    assert!(std::fs::write(&record, "{").is_ok());
    assert!(super::super::key_taken_back(&ctx, &its).is_err());
}

/// Record two renderers as what is installed on `ctx`'s machine.
fn two_renderers(ctx: &crate::app::Ctx) {
    use crate::test_support::{a_placed, an_installed};
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(crate::test_support::letting::a_renderer());
    let _ = register.record(an_installed(
        "lines",
        vec![a_placed("lines-adapter", &["metrics.render"], None)],
    ));
    let Some(kept) = crate::app::plugins::kept_at(ctx) else {
        unreachable!("this machine keeps what is installed");
    };
    let written = std::fs::write(kept, register.to_json().unwrap_or_default());
    assert!(written.is_ok(), "{written:?}");
}

#[test]
fn a_refused_act_gives_the_key_back_to_the_renderer_that_stays_and_otherwise_says_how() {
    use crate::test_support::letting::RENDERER_ADAPTER;
    let (ctx, at) = ctx("renderer-refused");
    two_renderers(&ctx);
    let config = at.join("config");
    let record = config.join(crate::config::paths::METRICS_RENDERER);
    let taken = || {
        crate::test_support::letting::renderer_keyed(&record, RENDERER_ADAPTER);
        let taken = crate::automations::renderer_key_taken_back(&ctx, &[RENDERER_ADAPTER]);
        let Ok(taken) = taken else {
            unreachable!("the key is taken back");
        };
        taken
    };
    let ended = |taken: crate::automations::Taken| {
        let refused = Box::new(super::super::nowhere_to_record());
        let said = taken.refusing(&ctx, refused);
        let keyed = std::fs::read_to_string(&record).is_ok_and(|kept| kept.contains("digest"));
        let seeding = said
            .remedies
            .iter()
            .any(|remedy| remedy.detail.as_deref() == Some("lemonfiber seed"));
        (keyed, seeding)
    };

    assert_eq!(ended(taken()), (true, false), "its renderer stays");
    let chosen = "metrics.render=lines-adapter";
    let written = crate::config::store::set(&config.join(".env"), FILLS_KEY, chosen);
    assert!(written.is_ok(), "{written:?}");
    assert_eq!(ended(taken()), (false, true), "chosen over");
    let installed = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(installed, "{").is_ok());
    assert_eq!(ended(taken()), (false, true), "what is installed unread");
}

#[tokio::test]
async fn a_choice_of_renderer_says_its_charts_stay_blank_until_a_seed_and_no_other_choice_does() {
    let (ctx, _) = ctx("renderer-unkeyed");
    two_renderers(&ctx);
    let noted = |reading: Option<crate::model::SubstitutionReport>| reading.map(|one| one.noted);

    let rendering = fill("metrics.render", "lines-adapter");
    let said = noted(super::substituting(&ctx, &rendering).await.ok());
    assert!(
        matches!(said.as_deref(), Some([one]) if one.starts_with("lines-adapter")
            && one.contains("lemonfiber seed")),
        "{said:?}"
    );
    let searching = fill("indexer.search", "nzbhydra2");
    let silent = noted(super::substituting(&ctx, &searching).await.ok());
    assert_eq!(silent, Some(Vec::new()));
}

/// Have the engine hold the part passed over stopped, on a network that went.
fn severed(ctx: &mut crate::app::Ctx) {
    let networks = lemonfiber_fixtures::networked::Networked::none();
    networks.standing(
        "id-prowlarr",
        crate::ports::docker::Endpoint {
            network: "lemonfiber_own__prowlarr".to_owned(),
            id: "an-earlier-one".to_owned(),
            address: None,
            aliases: Vec::new(),
        },
    );
    ctx.seams.networks = networks;
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["prowlarr"],
        Lifecycle::Exited,
        Health::None,
    ));
}

/// Chosen back, a part whose network went while it was stopped is created again before it
/// starts, and the reading names it.
#[tokio::test]
async fn a_part_chosen_back_after_its_network_went_is_created_again_first() {
    let (mut ctx, runner) = engine("parted-back", 0);
    let there = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;
    assert!(there.is_ok(), "{there:?}");
    severed(&mut ctx);
    let before = runner.seen().len();

    let read = super::substituting(&ctx, &fill("indexer.search", "prowlarr")).await;
    assert_eq!(
        read.ok().map(|read| (read.applied, read.created_again)),
        Some((
            false,
            vec![crate::model::CreatedAgain {
                service: "prowlarr".to_owned(),
                running: false,
            }]
        ))
    );
    assert_eq!(runner.seen().len(), before, "a reading runs nothing");
    let back = agreed(&ctx, fill("indexer.search", "prowlarr")).await;

    assert!(back.is_ok(), "{back:?}");
    let ran = runner.seen();
    let at = |verb: &str| {
        ran.iter().skip(before).position(|argv| {
            argv.iter().any(|word| word == verb) && argv.iter().any(|word| word == "prowlarr")
        })
    };
    assert!(at("rm").is_some() && at("rm") < at("up"), "{ran:?}");
}

/// One the engine will not take away cannot be created again, so it is not started and that is
/// said.
#[tokio::test(start_paused = true)]
async fn a_part_chosen_back_that_cannot_be_created_again_is_named_and_not_started() {
    let (mut ctx, _) = engine("parted-stuck", 0);
    let there = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;
    assert!(there.is_ok(), "{there:?}");
    severed(&mut ctx);
    let runner = Arc::new(
        Recording::answering(Ok(lemonfiber_fixtures::support::spoke("")))
            .but("rm", lemonfiber_fixtures::support::refused("in use")),
    );
    ctx.seams.runner = runner.clone();

    let back = agreed(&ctx, fill("indexer.search", "prowlarr")).await;

    assert!(
        back.as_ref().is_ok_and(|back| back
            .unran
            .iter()
            .any(|one| one.service == "prowlarr" && !one.because.why().is_empty())),
        "{back:?}"
    );
    assert!(runner.ran("rm"), "{:?}", runner.seen());
    assert!(!handed(&runner, "up", "prowlarr"), "{:?}", runner.seen());
}

/// The digest the project as last started gives `service`.
fn digest(ctx: &crate::app::Ctx, service: &str) -> Option<String> {
    let labels = crate::app::project::directory(ctx)?.join(crate::project::LABELS);
    let labels: serde_norway::Value =
        serde_norway::from_str(&std::fs::read_to_string(labels).ok()?).ok()?;
    let labelled = labels.get("services")?.get(service)?.get("labels")?;
    let digest = labelled.get(crate::ports::docker::ENTRY_LABEL)?.as_str()?;
    Some(digest.to_owned())
}

/// A choice names each running service it starts again beside the part it stops and the part it
/// starts, and none it leaves as it runs; a yes given to other services is refused.
#[tokio::test]
async fn a_choice_names_what_else_it_starts_again_and_is_agreed_to_with_it() {
    let (mut ctx, _) = engine("started-again", 0);
    let running = |up: &[&str]| Reporting::holding(up, Lifecycle::Running, Health::Healthy);
    ctx.seams.engine = Arc::new(running(&["prowlarr", "radarr", "sonarr"]));
    let there = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;
    assert!(there.is_ok(), "{there:?}");
    let (sonarr, radarr) = (digest(&ctx, "sonarr"), digest(&ctx, "radarr"));
    assert!(sonarr.is_some() && radarr.is_some());
    let labelled = |radarr: Option<&str>| {
        Arc::new(
            running(&["nzbhydra2", "radarr", "sonarr"])
                .labelled("sonarr", sonarr.as_deref(), &[])
                .labelled("radarr", radarr, &[]),
        )
    };

    ctx.seams.engine = labelled(Some("another entry"));
    let read = super::substituting(&ctx, &fill("indexer.search", "prowlarr")).await;

    let named = read
        .as_ref()
        .map(|read| (read.substitution.stops.clone(), read.restarts.clone()));
    assert_eq!(
        named.ok(),
        Some((vec!["nzbhydra2".to_owned()], vec!["radarr".to_owned()]))
    );
    ctx.seams.engine = labelled(radarr.as_deref());
    let answering = crate::app::Filling {
        agreement: read.ok().map(|read| read.agreement),
        ..fill("indexer.search", "prowlarr")
    };
    let refused = super::substituting(&ctx, &answering).await;
    assert_eq!(
        refused.err().map(|why| why.code),
        Some(crate::error::codes::wire::WIRING_MOVED)
    );
}
