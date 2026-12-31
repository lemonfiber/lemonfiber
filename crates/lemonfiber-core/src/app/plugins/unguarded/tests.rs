use std::sync::Arc;

use lemonfiber_contract::capabilities::network::egress;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::{Recording, Reporting};

use super::{freed, left, stopped, without};
use crate::app::Ctx;
use crate::model::{Waiting, Wanted};
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::egress::{guard, ran, recorded, GUARD};
use crate::wiring::Chosen;

/// The stack's own torrent client, which runs inside a guard's network.
const CLIENT: &str = "qbittorrent";

/// The stack's own guard.
const OWN: &str = "gluetun";

/// A machine running the stack's own guard, a second one a plugin brought and the client.
fn machine(name: &str) -> (Ctx, Arc<Recording>) {
    let runner = ran();
    let mut ctx = recorded(name, guard(), GUARD, Fake::silent(), runner.clone(), false);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &[OWN, GUARD, CLIENT],
        Lifecycle::Running,
        Health::Healthy,
    ));
    (ctx, runner)
}

/// The choice of `service` as the guard.
fn choosing(service: &str) -> String {
    format!("{}={service}", egress::CAPABILITY)
}

/// Whether `runner` was asked to stop `service`.
fn stops(runner: &Recording, service: &str) -> bool {
    runner.seen().iter().any(|argv| {
        ["stop", service]
            .iter()
            .all(|word| argv.iter().any(|said| said == word))
    })
}

#[tokio::test]
async fn a_client_is_stopped_while_two_guards_stand_and_none_is_chosen() {
    let (ctx, runner) = machine("unguarded-two");

    assert_eq!(stopped(&ctx, &[guard()]).await, None);

    assert!(stops(&runner, CLIENT), "{:?}", runner.seen());
    assert!(!stops(&runner, OWN), "{:?}", runner.seen());
    assert!(!stops(&runner, GUARD), "{:?}", runner.seen());
}

#[tokio::test]
async fn a_client_whose_guard_is_settled_runs_on() {
    let (alone, runner) = machine("unguarded-one");
    assert_eq!(stopped(&alone, &[]).await, None);
    assert!(!stops(&runner, CLIENT), "{:?}", runner.seen());

    let (chosen, runner) = machine("unguarded-chosen");
    let env = chosen.settings.env_file.clone().unwrap_or_default();
    assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &choosing(GUARD)).is_ok());
    assert_eq!(stopped(&chosen, &[guard()]).await, None);
    assert!(!stops(&runner, CLIENT), "{:?}", runner.seen());
}

/// One the engine would not stop is said to run on, and named by what an undo left.
#[tokio::test]
async fn a_client_the_engine_would_not_stop_is_named_with_why() {
    let (mut ctx, _) = machine("unguarded-unstopped");
    let refusing = Arc::new(Recording::answering(Ok(crate::ports::process::Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "no such engine".to_owned(),
    })));
    ctx.seams.runner = refusing;

    let said = stopped(&ctx, &[guard()]).await.map(|one| one.why.why());
    assert!(
        said.as_ref()
            .is_some_and(|why| why.contains(CLIENT) && why.contains("no such engine")),
        "{said:?}"
    );
    assert!(left(&ctx)
        .await
        .iter()
        .any(|one| one.because.contains(CLIENT)));
}

/// Choosing between the guards starts the client a running form holds, once.
#[tokio::test]
async fn choosing_a_guard_starts_what_waited_for_it() {
    let (ctx, _) = machine("unguarded-freed");
    let register = crate::app::plugins::read_or_empty(&ctx);
    let manifest = super::super::writing::stack_manifest(&ctx).ok();
    let chosen = Chosen::read(Some(&choosing(GUARD)));
    let substitution = manifest.as_ref().and_then(|manifest| {
        crate::wiring::substitute(
            manifest,
            register.installed(),
            &Chosen::default(),
            egress::CAPABILITY,
            GUARD,
        )
        .ok()
    });
    let (Some(manifest), Some(mut substitution)) = (manifest, substitution) else {
        unreachable!("the stack is read and the guard can be chosen");
    };

    for _ in 0..2 {
        freed(&ctx, (&manifest, &register), &chosen, &mut substitution).await;
    }

    let starts = substitution
        .starts
        .iter()
        .filter(|service| *service == CLIENT)
        .count();
    assert_eq!(starts, 1, "{:?}", substitution.starts);
}

/// What runs through or beside a service without its guard goes with it, and what waits for
/// a value alone does not.
#[test]
fn what_is_held_with_a_service_without_its_guard_goes_with_it() {
    let waiting = |service: &str, want: Wanted| Waiting {
        service: service.to_owned(),
        wants: vec![want],
    };
    let held = [
        waiting(
            "beside",
            Wanted::Beside {
                service: "through".to_owned(),
            },
        ),
        waiting(
            "through",
            Wanted::Service {
                service: "client".to_owned(),
            },
        ),
        waiting(
            "client",
            Wanted::Guard {
                capability: egress::CAPABILITY.to_owned(),
                candidates: Vec::new(),
            },
        ),
        waiting(
            "valued",
            Wanted::Secret {
                secret: "valued:key".to_owned(),
            },
        ),
    ];

    assert_eq!(
        without(&held).into_iter().collect::<Vec<_>>(),
        ["beside", "client", "through"]
    );
}
