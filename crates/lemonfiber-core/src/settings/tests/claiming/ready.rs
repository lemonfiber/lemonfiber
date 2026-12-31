//! Each part a first start started is claimed as soon as it and its adapter are ready,
//! whatever else the start is still waiting on, and one whose own wait runs out is
//! stopped again unasked.

use std::time::Duration;

use lemonfiber_fixtures::support::Reporting;
use lemonfiber_ports::docker::{Health, Lifecycle};

use super::{answering, asked_at, claiming_over, entered, CLAIM, PLUGIN};
use crate::error::codes::life::UNCLAIMED_STOPPED;

/// The answering plugin with a second service held back for the same key, which nothing
/// fronts.
fn with_a_slow_neighbour() -> String {
    PLUGIN.replacen(
        "[[secret]]\n",
        "[[service]]
id          = \"slow\"
name        = \"Slow\"
image       = \"example.invalid/slow\"
digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"
tag         = \"1.0.0\"
port        = 18081
bind        = \"lan\"
criticality = \"optional\"
config_path = \"/config\"

[service.env]
PRIVATE_KEY = { secret = \"private-key\" }

[[secret]]
",
        1,
    )
}

/// Each argument vector `machine`'s runner was handed that stops something.
fn stops(machine: &super::Machine) -> Vec<Vec<String>> {
    machine
        .runner
        .seen()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "stop"))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_part_ready_before_the_rest_of_its_start_is_claimed_without_waiting_for_the_rest() {
    let plugin = with_a_slow_neighbour();
    assert!(plugin.contains("id          = \"slow\""));
    let http = answering(&["ours"], &["open", "ours"]);
    let engine = crate::test_support::contracted_engine(&["answering", super::ADAPTER]).alongside(
        Reporting::holding(&["slow"], Lifecycle::Running, Health::Starting),
    );
    let machine = claiming_over("ready-first", http.clone(), &plugin, engine);

    let finished = tokio::select! {
        entered = entered(&machine) => Some(entered.map(|_| ())),
        () = tokio::time::sleep(Duration::from_secs(60)) => None,
    };

    assert!(finished.is_none(), "{finished:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_own_wait_runs_out_is_asked_nothing_and_stopped_again() {
    let http = answering(&["ours"], &["ours"]);
    let engine = Reporting::holding(&["answering"], Lifecycle::Running, Health::Starting)
        .alongside(crate::test_support::contracted_engine(&[super::ADAPTER]));
    let machine = claiming_over("never-ready", http.clone(), PLUGIN, engine);

    let refused = entered(&machine).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(UNCLAIMED_STOPPED)
    );
    let detail = refused
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert!(detail.contains("did not come up"), "{detail}");
    assert_eq!(asked_at(&http, CLAIM), 0);
    let stopped = stops(&machine);
    assert!(
        stopped
            .iter()
            .any(|argv| argv.iter().any(|word| word == "answering")),
        "{stopped:?}"
    );
}

/// Everything a start waits for ends within the one bound it is held to: once a part's own wait
/// has run out, a service of the stack that is still starting is given no wait of its own.
#[tokio::test(start_paused = true)]
async fn a_start_whose_services_never_come_up_ends_within_the_one_bound_it_names() {
    let http = answering(&["ours"], &["open"]);
    let services = ["answering", "homepage"];
    let engine = Reporting::holding(&services, Lifecycle::Running, Health::Starting)
        .alongside(crate::test_support::contracted_engine(&[super::ADAPTER]));
    let plugin = super::unheld::needing_nothing();
    let mut machine = claiming_over("one-bound", http, &plugin, engine);
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    let began = tokio::time::Instant::now();

    let started = crate::app::engine::lifecycle(
        &machine.ctx,
        &[],
        &crate::stack::compose::Action::Start(services.map(str::to_owned).to_vec()),
    )
    .await;

    let said = format!("{started:?}");
    assert!(
        started.is_err() && services.iter().all(|one| said.contains(one)),
        "{said}"
    );
    assert_eq!(began.elapsed(), machine.ctx.patience, "{said}");
}
