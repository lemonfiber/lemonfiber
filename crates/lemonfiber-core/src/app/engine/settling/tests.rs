use lemonfiber_manifest::{Criticality, Manifest};

use super::{guards_of, never_settled};
use crate::docker::{Service, State};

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
