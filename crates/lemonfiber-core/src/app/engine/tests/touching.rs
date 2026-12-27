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

/// A service that runs only on a schedule and one lemonfiber writes itself are in the
/// project and in none of what a whole form is over.
#[test]
fn what_runs_on_a_schedule_and_what_lemonfiber_writes_beside_a_service_are_left_out() {
    let project = crate::project::Project {
        text: "\
services:
  client: { profiles: [torrent] }
  client-adapter: { profiles: [torrent] }
  client-adapter-fence: { profiles: [torrent] }
  pass: { profiles: [torrent] }
  sweeper: { profiles: [torrent], scale: 0 }
  waiting: { profiles: [lemonfiber.waiting] }
"
        .to_owned(),
        topology: crate::topology::Topology::default(),
        fences: std::collections::BTreeMap::from([(
            "client-adapter".to_owned(),
            "client-adapter-fence".to_owned(),
        )]),
        unfenced: Vec::new(),
        unegressed: Vec::new(),
        unrendered: Vec::new(),
        routes_out: std::collections::BTreeMap::new(),
        owing: Vec::new(),
        waiting: Vec::new(),
    };
    let plan = crate::stack::closure::Plan::one("client", "torrent");

    for whole in [Action::Up, Action::Stop(Vec::new())] {
        assert_eq!(
            crate::app::engine::composing::touched(&whole, &plan, &project),
            ["client", "client-adapter"],
            "{whole:?}"
        );
    }
}
