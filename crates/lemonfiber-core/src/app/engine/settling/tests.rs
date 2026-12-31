use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_manifest::{Criticality, Manifest};

use super::{guards_of, never_settled, settled_into};
use crate::app::engine::installing::{unstarted, Offline};
use crate::app::engine::recreated::Containers;
use crate::docker::{Service, State};
use crate::error::codes::stack::GUARD_UNCLOSED;
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::closure::resolve;
use crate::stack::compose::Action;
use crate::test_support::egress;

/// The service `id` in `state`, needing `needs`.
fn service(id: &str, state: State, needs: &[&str]) -> Service {
    Service {
        id: id.to_owned(),
        name: id.to_owned(),
        describes: String::new(),
        profile: String::new(),
        forms: Vec::new(),
        state,
        criticality: Criticality::Core,
        depends_on: needs.iter().map(|&one| one.to_owned()).collect(),
        exit: None,
    }
}

/// `ids` as the ids of services.
fn named(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|&id| id.to_owned()).collect()
}

#[test]
fn what_is_missing_is_the_guards_fault_only_where_everything_waits_for_one() {
    let services = [
        service("client", State::AwaitingGuard, &["guard"]),
        service("other", State::AwaitingGuard, &["guard"]),
        service("apart", State::Starting, &[]),
        service("up", State::Healthy, &["another"]),
    ];

    assert_eq!(
        guards_of(&services, &named(&["client", "other"])),
        ["guard"]
    );
    assert!(guards_of(&services, &named(&["client", "apart"])).is_empty());
    assert!(guards_of(&services, &[]).is_empty());
}

#[tokio::test]
async fn a_start_that_waited_for_a_guard_in_vain_fails_on_the_guard() {
    let ctx = crate::test_support::a_context().build();
    let Ok(manifest) = Manifest::from_toml(lemonfiber_bundled::STACK) else {
        unreachable!("the embedded stack parses");
    };
    let waiting = named(&["client"]);

    let problem = never_settled(&ctx, &manifest, &waiting, (&[], &named(&["guard"]))).await;
    assert_eq!(problem.code, crate::app::NEVER_SETTLED);
    assert_eq!(
        problem.summary,
        "guard did not close its network, so what runs inside it was not started: client"
    );

    let problem = never_settled(&ctx, &manifest, &waiting, (&[], &[])).await;
    assert_eq!(problem.summary, "client did not finish starting");
}

#[tokio::test]
async fn a_start_whose_guard_did_not_run_its_last_rules_fails_on_that() {
    let engine = Reporting::holding(&["gluetun"], Lifecycle::Running, Health::Healthy);
    let ctx = egress::sheltering("settling-unclosed", engine)
        .with_program(Proving::exiting(1, "open: it was let go\n"))
        .with_patience(std::time::Duration::ZERO);
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the embedded stack reads");
    };
    let manifest = egress::lasting(manifest, Some("/iptables/post-rules.txt"));
    let forms = ["library".to_owned()];
    let Ok(plan) = resolve(&manifest, &forms, ctx.settings.supported()) else {
        unreachable!("the form resolves");
    };
    let nothing = Offline {
        installs: Vec::new(),
        offer: None,
        coming: Vec::new(),
        restarts: Vec::new(),
    };
    let mut report = unstarted("up", plan, nothing);
    let addressed = named(&["client"]);
    let reached = (&Action::Up, &addressed[..], &Containers::default());

    let settled = settled_into(&ctx, &manifest, &mut report, reached).await;

    assert_eq!(
        settled.err().map(|problem| problem.code),
        Some(GUARD_UNCLOSED)
    );
}
