//! Every action, every reason the stack holds a service back, and every chooser, through
//! the one gate.

use super::{gated, Chooser, Hold};
use crate::error::codes::stack::{
    SERVICE_OWED, SERVICE_SHUT, SERVICE_UNEGRESSED, SERVICE_UNFENCED, SERVICE_WAITING,
};
use crate::error::Code;
use crate::stack::compose::Action;

use super::super::holding::tests::holding_back;
use super::super::registry::GivenUp;

/// Each service of [`holding_back`] the stack holds, with the refusal a chooser that may
/// not pass its hold meets: kept shut, owed, held with an owed one, waiting for a value, held beside
/// one waiting, unfenced and unegressed.
const HELD: [(&str, Code); 7] = [
    ("cinema", SERVICE_SHUT),
    ("tunnel", SERVICE_OWED),
    ("tunnel-beside", SERVICE_OWED),
    ("reader", SERVICE_WAITING),
    ("reader-beside", SERVICE_WAITING),
    ("solver", SERVICE_UNFENCED),
    ("seerr", SERVICE_UNEGRESSED),
];

const CHOOSERS: [Chooser; 4] = [
    Chooser::Naming,
    Chooser::Leaving,
    Chooser::Proving,
    Chooser::KeepingOut,
];

/// Each action that runs `service` by name.
fn running(service: &str) -> [Action; 3] {
    [
        Action::Start(vec!["navidrome".to_owned(), service.to_owned()]),
        Action::Restart(vec![service.to_owned()]),
        Action::Once(service.to_owned()),
    ]
}

/// What each reader of `reader` waits for.
fn wanting() -> Vec<crate::model::Waiting> {
    vec![crate::model::Waiting {
        service: "reader".to_owned(),
        wants: vec![crate::model::Wanted::Secret {
            secret: "reader:key".to_owned(),
        }],
    }]
}

#[test]
fn every_action_running_a_held_service_by_name_is_refused_for_its_hold_by_every_chooser() {
    let project = holding_back();
    for (service, code) in HELD {
        for action in running(service) {
            for chooser in CHOOSERS {
                let passed = (chooser == Chooser::Proving && code == SERVICE_OWED)
                    || (chooser == Chooser::KeepingOut
                        && [SERVICE_OWED, SERVICE_SHUT].contains(&code));
                let refused = gated(&action, &project, chooser, &GivenUp::default(), wanting)
                    .err()
                    .map(|problem| problem.code);
                assert_eq!(
                    refused,
                    (!passed).then_some(code),
                    "{service} {action:?} {chooser:?}"
                );
            }
        }
    }
}

#[test]
fn an_action_naming_nothing_held_or_running_nothing_by_name_passes_for_every_chooser() {
    let project = holding_back();
    let names = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
    let every: Vec<&str> = HELD.iter().map(|(service, _)| *service).collect();
    let actions = [
        Action::Up,
        Action::Down,
        Action::Start(Vec::new()),
        Action::Restart(Vec::new()),
        Action::Start(names(&["navidrome"])),
        Action::Stop(names(&every)),
        Action::Pull(names(&every)),
        Action::Remove(names(&every)),
    ];
    for action in actions {
        for chooser in CHOOSERS {
            assert!(
                gated(&action, &project, chooser, &GivenUp::default(), wanting).is_ok(),
                "{action:?} {chooser:?}"
            );
        }
    }
}

#[test]
fn a_refusal_for_a_value_names_what_the_service_waits_for_never_its_value() {
    let refused = gated(
        &Action::Restart(vec!["reader".to_owned()]),
        &holding_back(),
        Chooser::Naming,
        &GivenUp::default(),
        wanting,
    )
    .err();
    assert_eq!(
        refused.and_then(|problem| problem.detail).as_deref(),
        Some("reader waits for the secret reader:key")
    );
}

#[test]
fn a_service_both_owed_and_unfenced_is_refused_for_its_fence_where_its_proof_may_pass() {
    let mut project = holding_back();
    project
        .unfenced
        .push(("tunnel".to_owned(), crate::fence::Unfenced::Unaddressed));
    assert_eq!(
        gated(
            &Action::Start(vec!["tunnel".to_owned()]),
            &project,
            Chooser::Proving,
            &GivenUp::default(),
            Vec::new
        )
        .err()
        .map(|problem| problem.code),
        Some(SERVICE_UNFENCED)
    );
}

#[test]
fn why_a_service_is_held_back_is_said_in_the_words_a_start_naming_it_is_refused_with() {
    let project = holding_back();
    for (service, _) in HELD {
        let refused = gated(
            &Action::Start(vec![service.to_owned()]),
            &project,
            Chooser::Naming,
            &GivenUp::default(),
            wanting,
        )
        .err();
        assert_eq!(
            Hold::said(&project, service, wanting),
            refused.map(|problem| problem.detail.unwrap_or(problem.summary)),
            "{service}"
        );
    }
    assert_eq!(Hold::said(&project, "navidrome", wanting), None);
}
