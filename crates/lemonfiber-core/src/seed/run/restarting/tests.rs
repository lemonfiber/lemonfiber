use std::sync::Arc;

use lemonfiber_contract::Contracted;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Recording;

use super::Restarting;
use crate::app::engine::Chooser;
use crate::app::Ctx;
use crate::journal::Kind;
use crate::ports::process::Output;
use crate::ports::service::{Applied, Failure};
use crate::seed::State;
use crate::test_support::media;

/// A machine with the media server moved into its plugin, its stack written at a project
/// of its own, running programs as `runner` does.
fn machine(name: &str, runner: Arc<Recording>) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let project = scratch.path().to_path_buf();
    std::mem::forget(scratch);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::unguarded_embedded())
        .runner(runner)
        .build();
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(project.join(".env"));
    media::reaching(ctx)
}

fn ran() -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })))
}

/// The media server's adapter, saying its upstream answers, as what restarts it.
fn restarting() -> Restarting {
    Restarting {
        adapter: Contracted::new(
            Fake::by_path(vec![(
                "/lemonfiber/adapter/v1/ready",
                Answer::reply(200, "true"),
            )]),
            "http://jellyfin-adapter:8080",
            "jellyfin-adapter",
            "k3y",
        ),
        upstream: "jellyfin".to_owned(),
        rehearsal: None,
    }
}

fn restarts(runner: &Recording) -> usize {
    runner
        .seen()
        .iter()
        .filter(|argv| argv.iter().any(|word| word == "restart"))
        .count()
}

fn journalled(ctx: &Ctx) -> Vec<Kind> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .map(|change| change.kind.clone())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(start_paused = true)]
async fn what_is_in_force_at_once_is_wired_and_a_failure_is_unreached() {
    let runner = ran();
    let ctx = machine("restarting-now", runner.clone());
    let restarting = restarting();

    assert_eq!(
        restarting.taken_up(&ctx, Ok(Applied::Now)).await,
        State::Wired
    );
    let unreached = || Failure::Unavailable {
        service: "jellyfin-adapter".to_owned(),
    };
    assert_eq!(
        restarting.taken_up(&ctx, Err(unreached())).await,
        crate::seed::unreached(&unreached())
    );
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn what_is_in_force_once_it_restarts_restarts_the_upstream_journalled_first() {
    let runner = ran();
    let ctx = machine("restarting-restart", runner.clone());

    let state = restarting().taken_up(&ctx, Ok(Applied::OnRestart)).await;

    assert_eq!(
        state,
        State::Restarted {
            service: "jellyfin".to_owned(),
            left: None,
        }
    );
    assert_eq!(restarts(&runner), 1);
    assert!(journalled(&ctx).contains(&Kind::Restarted {
        service: "jellyfin".to_owned()
    }));
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_sibling_is_restarted_beside_its_upstream_each_journalled() {
    let runner = ran();
    let ctx = machine("restarting-sibling", runner.clone());
    let sibling = Restarting {
        rehearsal: Some("jellyfin-adapter".to_owned()),
        ..restarting()
    };

    let state = sibling.taken_up(&ctx, Ok(Applied::OnRestart)).await;

    assert_eq!(
        state,
        State::Restarted {
            service: "jellyfin and jellyfin-adapter".to_owned(),
            left: None,
        }
    );
    assert_eq!(restarts(&runner), 2);
    let kept = journalled(&ctx);
    for service in ["jellyfin", "jellyfin-adapter"] {
        assert!(kept.contains(&Kind::Restarted {
            service: service.to_owned()
        }));
    }
}

/// The upstream reads what was applied only once it starts, so it starts after its sibling:
/// where the sibling does not, the next pass finds both still owed.
#[tokio::test(start_paused = true)]
async fn a_rehearsal_sibling_that_does_not_start_leaves_the_upstream_as_it_runs() {
    let failing = Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "no such container".to_owned(),
    };
    let runner = Arc::new(
        Recording::answering(Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }))
        .but("jellyfin-adapter", failing),
    );
    let ctx = machine("restarting-failed-sibling", runner.clone());
    let sibling = Restarting {
        rehearsal: Some("jellyfin-adapter".to_owned()),
        ..restarting()
    };

    let state = sibling.taken_up(&ctx, Ok(Applied::OnRestart)).await;

    assert!(
        matches!(&state, State::Failed { detail } if detail.ends_with("no such container")),
        "{state:?}"
    );
    let started = |id: &str| {
        let kept = journalled(&ctx);
        kept.contains(&Kind::Restarted {
            service: id.to_owned(),
        })
    };
    assert_eq!(
        [started("jellyfin-adapter"), started("jellyfin")],
        [true, false]
    );
    assert_eq!(restarts(&runner), 1);
}

#[tokio::test(start_paused = true)]
async fn a_restart_nothing_can_journal_is_not_made() {
    let runner = ran();
    let mut ctx = machine("restarting-unjournalled", runner.clone());
    ctx.settings.env_file = None;

    let state = restarting().taken_up(&ctx, Ok(Applied::OnRestart)).await;

    assert!(
        matches!(&state, State::Failed { detail }
            if detail.starts_with("jellyfin takes it up only once it starts again")
                && detail.contains("there is nowhere to journal the restart")),
        "{state:?}"
    );
    assert_eq!(restarts(&runner), 0);

    let ctx = machine("restarting-unwritable", runner.clone());
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(&journal);

    let state = restarting().taken_up(&ctx, Ok(Applied::OnRestart)).await;

    assert!(
        matches!(&state, State::Failed { detail } if detail.contains("could not be journalled")),
        "{state:?}"
    );
    assert_eq!(restarts(&runner), 0);
}

#[test]
fn an_adapter_restarts_the_upstream_it_fronts_and_a_service_fronting_none_itself() {
    let mut adapter = crate::test_support::a_placed("server-adapter", &["media.serve"], Some(8080));
    adapter.speaks = vec!["media.serve@1".to_owned()];
    adapter.fronts = Some("server".to_owned());
    let upstream = crate::test_support::a_placed("server", &[], Some(8096));
    let installed = [crate::test_support::an_installed(
        "serving",
        vec![adapter, upstream],
    )];
    let manifest = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK).ok();
    let fillers = manifest.map(|manifest| {
        crate::wiring::Fillers::of(
            &manifest,
            &installed,
            &crate::wiring::Chosen::default(),
            None,
        )
    });
    let contracted = || Contracted::new(Fake::by_path(Vec::new()), "http://a", "a", "k");
    let upstream_of = |id: &str| {
        fillers.as_ref().and_then(|fillers| {
            fillers
                .service(id)
                .map(|asker| Restarting::of(fillers, asker, contracted()).upstream)
        })
    };

    assert_eq!(upstream_of("server-adapter").as_deref(), Some("server"));
    assert_eq!(upstream_of("server").as_deref(), Some("server"));
}

/// `ctx`'s record of what is installed, rewritten with the media server's adapter owing
/// the proof that it speaks what it says; where it is written.
fn sibling_owing(ctx: &Ctx) -> std::path::PathBuf {
    let at = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::PLUGINS))
        .unwrap_or_default();
    let mut register = std::fs::read_to_string(&at)
        .ok()
        .and_then(|text| crate::plugin::Register::parse(&text).ok())
        .unwrap_or_else(crate::plugin::Register::empty);
    let plugin = register
        .installed()
        .iter()
        .find(|one| {
            one.services
                .iter()
                .any(|placed| placed.service == "jellyfin-adapter")
        })
        .map(|one| one.plugin.clone())
        .unwrap_or_default();
    register.changing(&plugin, |one| {
        one.owed = vec![crate::plugin::speaking("jellyfin-adapter").proof];
    });
    assert!(std::fs::write(&at, register.to_json().unwrap_or_default()).is_ok());
    at
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_sibling_the_gate_holds_is_left_as_it_is_and_said_so() {
    let runner = ran();
    let ctx = machine("restarting-held-sibling", runner.clone());
    sibling_owing(&ctx);
    let sibling = Restarting {
        rehearsal: Some("jellyfin-adapter".to_owned()),
        ..restarting()
    };

    let restarted = sibling.restarted(&ctx, Chooser::Proving).await;

    assert!(
        restarted.as_ref().is_ok_and(|left| left
            .as_deref()
            .is_some_and(|why| why.starts_with("jellyfin-adapter was left as it is: "))),
        "{restarted:?}"
    );
    assert_eq!(restarts(&runner), 1);
    assert_eq!(
        journalled(&ctx),
        vec![Kind::Restarted {
            service: "jellyfin".to_owned()
        }]
    );

    let state = sibling.taken_up(&ctx, Ok(Applied::OnRestart)).await;

    assert!(
        matches!(&state, State::Restarted { service, left: Some(_) } if service == "jellyfin"),
        "{state:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_sibling_over_a_record_that_cannot_be_read_restarts_nothing() {
    let runner = ran();
    let ctx = machine("restarting-unread-sibling", runner.clone());
    let at = sibling_owing(&ctx);
    assert!(std::fs::write(&at, "not a record").is_ok());
    let sibling = Restarting {
        rehearsal: Some("jellyfin-adapter".to_owned()),
        ..restarting()
    };

    let restarted = sibling.restarted(&ctx, Chooser::Proving).await;

    assert!(restarted.is_err(), "{restarted:?}");
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn a_claim_restart_that_leaves_a_held_sibling_says_so() {
    let runner = ran();
    let mut ctx = machine("restarting-claim-said-sibling", runner.clone());
    sibling_owing(&ctx);
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    ctx.narrator = heard.clone();
    let claimed = crate::seed::run::owning::Restarted {
        ctx: &ctx,
        restarting: Restarting {
            rehearsal: Some("jellyfin-adapter".to_owned()),
            ..restarting()
        },
        stops: true,
        left: &crate::seed::run::owning::Left::default(),
    };

    let restarted = crate::seed::run::owning::Restarts::restarted(&claimed).await;

    assert!(restarted.is_ok(), "{restarted:?}");
    assert_eq!(restarts(&runner), 1);
    assert!(
        heard
            .said()
            .iter()
            .any(|said| said.starts_with("jellyfin-adapter was left as it is: ")),
        "{:?}",
        heard.said()
    );
}

#[tokio::test(start_paused = true)]
async fn a_claim_that_starts_its_upstream_again_keeps_the_sibling_it_left_for_its_report() {
    use crate::seed::run::owning::{Left, Restarts as _};
    let runner = ran();
    let ctx = machine("restarting-claim-held-sibling", runner.clone());
    sibling_owing(&ctx);
    let left = Left::default();
    let restarted = crate::seed::run::owning::Restarted {
        ctx: &ctx,
        restarting: Restarting {
            rehearsal: Some("jellyfin-adapter".to_owned()),
            ..restarting()
        },
        stops: true,
        left: &left,
    };

    let done = restarted.restarted().await;

    assert!(done.is_ok(), "{done:?}");
    let held = left.into_inner().unwrap_or_default().held;
    assert!(
        matches!(held.as_slice(), [one]
            if matches!(&one.state, State::Restarted { service, left: Some(why) }
                if service == "jellyfin" && why.starts_with("jellyfin-adapter was left as it is: "))),
        "{held:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_stopped_upstream_whose_network_went_is_created_again_before_it_restarts() {
    let runner = ran();
    let mut ctx = machine("restarting-severed", runner.clone());
    let networks = lemonfiber_fixtures::networked::Networked::none();
    networks.standing(
        "id-jellyfin",
        crate::ports::docker::Endpoint {
            network: "lemonfiber_own__jellyfin".to_owned(),
            id: "an-earlier-one".to_owned(),
            address: None,
            aliases: Vec::new(),
        },
    );
    ctx.seams.networks = networks;
    ctx.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::holding(
        &["jellyfin"],
        crate::ports::docker::Lifecycle::Exited,
        crate::ports::docker::Health::None,
    ));

    let came_to = super::restart(&ctx, "jellyfin").await;

    assert_eq!(came_to, Ok(()));
    let ran = runner.seen();
    let at = |verb: &str| {
        ran.iter()
            .position(|argv| argv.iter().any(|word| word == verb))
    };
    assert!(
        at("rm").is_some() && at("rm") < at("create") && at("create") < at("restart"),
        "{ran:?}"
    );
}

fn applying(answered: Applied) -> super::Applying<'static> {
    Box::pin(std::future::ready(Ok(answered)))
}

/// What the upstream answers after a restart that failed is what was written to it, so only
/// the note says that it does not run with it.
#[tokio::test(start_paused = true)]
async fn a_restart_that_failed_is_owed_until_one_comes_through() {
    let failing = Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "no such container".to_owned(),
    };
    let mut ctx = machine(
        "restarting-owed",
        Arc::new(Recording::answering(Ok(failing))),
    );
    assert_eq!(restarting().owes(&ctx), Ok(false));

    let failed = restarting()
        .applying(&ctx, applying(Applied::OnRestart))
        .await;

    assert!(matches!(failed, State::Failed { .. }), "{failed:?}");
    assert_eq!(restarting().owes(&ctx), Ok(true));
    let runner = ran();
    ctx.seams.runner = runner.clone();
    let again = restarting().applying(&ctx, applying(Applied::Now)).await;
    assert!(matches!(again, State::Restarted { .. }), "{again:?}");
    assert_eq!(restarts(&runner), 1);
    assert_eq!(restarting().owes(&ctx), Ok(false));
}

#[tokio::test(start_paused = true)]
async fn what_is_in_force_at_once_owes_no_restart() {
    let runner = ran();
    let ctx = machine("restarting-unowed", runner.clone());

    let state = restarting().applying(&ctx, applying(Applied::Now)).await;

    assert_eq!(state, State::Wired);
    assert_eq!(restarting().owes(&ctx), Ok(false));
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_applied_where_its_restart_cannot_be_noted() {
    let ctx = machine("restarting-unnoted", ran());
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    let asked = std::sync::atomic::AtomicBool::new(false);

    let state = restarting()
        .applying(
            &ctx,
            Box::pin(async {
                asked.store(true, std::sync::atomic::Ordering::Relaxed);
                Ok(Applied::Now)
            }),
        )
        .await;

    assert!(matches!(state, State::Failed { .. }), "{state:?}");
    assert!(!asked.into_inner());
}

/// The media server with its adapter as the rehearsal sibling it restarts.
fn beside_a_sibling() -> Restarting {
    Restarting {
        rehearsal: Some("jellyfin-adapter".to_owned()),
        ..restarting()
    }
}

/// The upstream took up what changed and its sibling did not, so later passes find the
/// upstream as it should be: the sibling is said to be left until the gate passes it, and
/// then started again alone.
#[tokio::test(start_paused = true)]
async fn a_sibling_left_as_it_was_is_started_again_alone_once_the_gate_passes_it() {
    let runner = ran();
    let mut ctx = machine("restarting-sibling-later", runner.clone());
    assert_eq!(beside_a_sibling().already(&ctx).await, State::AlreadyWired);
    let plugins = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    let installed = plugins.as_ref().and_then(|at| std::fs::read(at).ok());
    let at = sibling_owing(&ctx);
    let left = beside_a_sibling()
        .applying(&ctx, applying(Applied::OnRestart))
        .await;
    assert!(
        matches!(&left, State::Restarted { service, left: Some(_) } if service == "jellyfin"),
        "{left:?}"
    );
    assert_eq!(restarting().owes(&ctx), Ok(false));

    let still = beside_a_sibling().already(&ctx).await;
    assert!(
        matches!(&still, State::Skipped { reason }
            if reason.starts_with("jellyfin-adapter was left as it is: ")),
        "{still:?}"
    );
    assert_eq!(restarts(&runner), 1);

    assert!(installed.is_some_and(|installed| std::fs::write(&at, installed).is_ok()));
    ctx.dry_run = true;
    let would = beside_a_sibling().already(&ctx).await;
    assert!(
        matches!(&would, State::WouldWire { ours: Some(ours), .. }
            if ours.ends_with("jellyfin-adapter may restart to take it up")),
        "{would:?}"
    );
    ctx.dry_run = false;
    assert_eq!(
        beside_a_sibling().already(&ctx).await,
        State::Restarted {
            service: "jellyfin-adapter".to_owned(),
            left: None,
        }
    );
    assert_eq!(restarts(&runner), 2);
    assert_eq!(beside_a_sibling().already(&ctx).await, State::AlreadyWired);
}

#[tokio::test(start_paused = true)]
async fn a_sibling_that_cannot_be_told_of_or_started_is_said_not_to_have_been() {
    let failing = Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "no such container".to_owned(),
    };
    let ctx = machine(
        "restarting-sibling-failing",
        Arc::new(Recording::answering(Ok(failing))),
    );
    assert_eq!(super::owed::noted(&ctx, "jellyfin-adapter"), Ok(false));

    let failed = beside_a_sibling().already(&ctx).await;
    assert!(
        matches!(&failed, State::Failed { detail } if detail.ends_with("no such container")),
        "{failed:?}"
    );

    let register = sibling_owing(&ctx);
    assert!(std::fs::write(&register, "not a record").is_ok());
    let unread = beside_a_sibling().already(&ctx).await;
    assert!(matches!(unread, State::Failed { .. }), "{unread:?}");

    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    let untold = beside_a_sibling().already(&ctx).await;
    assert!(
        matches!(&untold, State::Failed { detail } if detail.contains("owed-restarts.json")),
        "{untold:?}"
    );
}
