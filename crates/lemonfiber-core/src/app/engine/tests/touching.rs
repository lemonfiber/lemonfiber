//! What an action over a whole form touches: every service the form's profiles start, an
//! adapter and any other service only an installed plugin brings as much as the stack's own.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::sweeping::{machine_running, running};
use crate::app::{Command, Ctx, Outcome};
use crate::model::Switched;
use crate::plugin::{Installed, Reached};
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::compose::Action;
use crate::test_support::{a_placed, an_installed};

/// A machine whose engine is `engine`, with nothing installed.
fn machine(name: &str, engine: Reporting) -> (Scratch, Ctx) {
    machine_running(
        name,
        &Networked::none(),
        Arc::new(Recording::answering(Ok(spoke("")))),
        engine,
    )
}

/// `installed` recorded as installed on the machine of `ctx`.
fn recorded(ctx: &Ctx, installed: Installed) {
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(installed).is_ok());
    let kept = crate::app::plugins::kept_at(ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
}

/// What a rehearsed switch to `form` says it would move.
async fn switched(ctx: &Ctx, form: &str) -> Switched {
    let switch = Command::Switch {
        forms: vec![form.to_owned()],
        offer: None,
    };
    let Ok(Outcome::Lifecycle(report)) =
        crate::app::dispatch(switch, &ctx.clone().rehearsing()).await
    else {
        unreachable!("a rehearsed switch answers with its report");
    };
    report
        .switched
        .unwrap_or_else(|| unreachable!("a switch says what it moves"))
}

#[tokio::test]
async fn a_stop_of_a_form_writes_an_adapter_down_as_stopped() {
    let stopped = ["caddy", "caddy-adapter"];
    let (_dir, ctx) = machine(
        "touching-stopped",
        Reporting::holding(&stopped, Lifecycle::Exited, Health::None),
    );
    crate::test_support::adapted::parts_recorded(&ctx);

    let report = Box::pin(crate::app::engine::lifecycle(
        &ctx,
        &["library".to_owned()],
        &Action::Stop(Vec::new()),
    ))
    .await;

    assert!(report.is_ok(), "{:?}", report.err());
    let halted = crate::app::engine::halted::load(&ctx);
    let held = ctx.seams.engine.list(&ctx.settings.project).await;
    let held = held.unwrap_or_default();
    assert_eq!(held.len(), stopped.len());
    for container in &held {
        assert!(halted.holds(container), "{}", container.service);
    }
}

#[tokio::test]
async fn a_switch_to_a_form_keeps_the_adapters_it_holds_running() {
    let up = ["door", "caddy-adapter", "seerr-adapter"];
    let (_dir, ctx) = machine("touching-kept", running(&up));
    crate::test_support::adapted::parts_recorded(&ctx);

    let moved = switched(&ctx, "library").await;

    assert_eq!(moved.stopped, Vec::<String>::new());
    for service in up {
        assert!(moved.kept.iter().any(|one| one == service), "{moved:?}");
        assert!(!moved.started.iter().any(|one| one == service), "{moved:?}");
    }
}

#[tokio::test]
async fn a_switch_away_from_a_form_stops_what_a_plugin_runs_with_it_alone() {
    let (_dir, ctx) = machine("touching-left", running(&["komga"]));
    let mut komga = an_installed("komga", vec![a_placed("komga", &[], None)]);
    komga.forms = vec!["library".to_owned()];
    recorded(&ctx, komga);

    let moved = switched(&ctx, "search").await;
    let kept = switched(&ctx, "library").await;

    assert_eq!(moved.stopped, ["komga"]);
    let profile = crate::plugin::profile("komga");
    assert!(
        moved
            .stop_command
            .is_some_and(|command| command.contains(&profile)),
        "the profile it sits in is active for the stop"
    );
    assert_eq!(kept.stopped, Vec::<String>::new());
    assert!(kept.kept.iter().any(|one| one == "komga"), "{kept:?}");
}

#[tokio::test]
async fn a_port_only_a_plugins_service_publishes_is_asked_after_before_a_start() {
    const PORT: u16 = 6969;
    let theirs = Reporting::holding(&["theirs"], Lifecycle::Running, Health::None)
        .belonging_to("elsewhere")
        .publishing(&[("theirs", "0.0.0.0", PORT)]);
    let (_dir, ctx) = machine("touching-port", theirs);
    let ctx = ctx.with_images(Pulled::holding(vec![Pulled::image(
        "theirs:1",
        1,
        &["elsewhere"],
    )]));
    let mut tracker = a_placed("tracker", &[], None);
    tracker.reached = Some(Reached::Loopback {
        port: PORT,
        group: None,
    });
    recorded(&ctx, an_installed("tracker", vec![tracker]));
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack a test stands on reads");
    };

    let found =
        crate::app::preflight::conflicting_ports(&ctx, &manifest, &["tracker".to_owned()]).await;

    assert_eq!(
        found
            .iter()
            .map(|one| (one.port, one.wanted_by.as_str()))
            .collect::<Vec<_>>(),
        [(PORT, "tracker")]
    );
}

/// A project of two forms: one with an adapter behind a fence, a service on a schedule, the
/// pass service and one service held back, the other with one held back too.
fn holding_back() -> crate::project::Project {
    let mut project = crate::test_support::a_project(
        "\
services:
  client: { profiles: [torrent] }
  client-adapter: { profiles: [torrent] }
  client-adapter-fence: { profiles: [torrent] }
  pass: { profiles: [torrent] }
  sweeper: { profiles: [torrent], scale: 0 }
  waiting: { profiles: [lemonfiber.waiting, lemonfiber.stopping.torrent] }
  elsewhere: { profiles: [lemonfiber.waiting, lemonfiber.stopping.media] }
",
    );
    project.fences.insert(
        "client-adapter".to_owned(),
        "client-adapter-fence".to_owned(),
    );
    project
}

/// A service that runs only on a schedule and one lemonfiber writes itself are in the
/// project and in none of what a whole form is over, and one held back is in what stops it
/// alone.
#[test]
fn a_whole_form_is_over_what_it_keeps_running_and_its_stop_over_what_is_held_back_too() {
    let project = holding_back();
    let plan = crate::stack::closure::Plan::one("client", "torrent");
    let over = |action: &Action| {
        let acting = crate::app::engine::composing::reached_by(action, &plan, &project);
        crate::app::engine::composing::touched(action, &acting, &project)
    };

    for starting in [
        Action::Up,
        Action::Start(Vec::new()),
        Action::Restart(Vec::new()),
        Action::Pull(Vec::new()),
    ] {
        assert_eq!(
            over(&starting),
            ["client", "client-adapter"],
            "{starting:?}"
        );
    }
    for stopping in [Action::Down, Action::Stop(Vec::new())] {
        assert_eq!(
            over(&stopping),
            ["client", "client-adapter", "waiting"],
            "{stopping:?}"
        );
    }
}

/// The command stopping or taking down everything activates what the project holds back, by
/// the profile each such service sits in when it is not; no other command does.
#[tokio::test]
async fn only_a_stop_of_everything_activates_what_the_project_holds_back() {
    let (_dir, mut ctx) = machine("touching-held", Reporting::absent());
    ctx.settings.protocols = crate::config::Protocols::both();
    let stopping = crate::project::stopping("torrent");
    let named = vec!["qbittorrent".to_owned()];

    for (action, reached) in [
        (Action::Down, true),
        (Action::Stop(Vec::new()), true),
        (Action::Stop(named.clone()), false),
        (Action::Up, false),
        (Action::Start(Vec::new()), false),
        (Action::Restart(Vec::new()), false),
        (Action::Pull(Vec::new()), false),
    ] {
        let invoked = Box::pin(crate::app::engine::invocation(&ctx, &[], &action)).await;
        let command = invoked.map(|one| one.command).unwrap_or_default();
        assert!(
            command.contains(&"torrent".to_owned()),
            "{action:?}: {command:?}"
        );
        assert_eq!(
            command.contains(&stopping),
            reached,
            "{action:?}: {command:?}"
        );
        for held in [
            crate::project::WAITING,
            crate::project::REPLACED,
            crate::project::UNFENCED,
            crate::project::UNEGRESSED,
        ] {
            assert!(
                !command.contains(&held.to_owned()),
                "{action:?}: {command:?}"
            );
        }
    }
}
