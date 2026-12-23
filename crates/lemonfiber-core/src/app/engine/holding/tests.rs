use crate::stack::compose::Action;

/// A project holding back one fenced, one egressing and one owed service, and one waiting
/// for a value only the operator gives.
fn holding_back() -> crate::project::Project {
    crate::project::Project {
        text: String::new(),
        topology: crate::topology::Topology::default(),
        unfenced: vec![("solver".to_owned(), crate::fence::Unfenced::Unaddressed)],
        unegressed: vec![("seerr".to_owned(), crate::egress::Unegressed::Unaddressed)],
        unrendered: Vec::new(),
        routes_out: std::collections::BTreeMap::new(),
        owing: vec!["tunnel".to_owned()],
        waiting: vec!["tunnel".to_owned(), "reader".to_owned()],
    }
}

fn start(services: &[&str]) -> Action {
    Action::Start(services.iter().map(|one| (*one).to_owned()).collect())
}

#[test]
fn a_start_lemonfiber_chose_leaves_out_each_service_held_back_and_keeps_the_rest() {
    assert_eq!(
        super::leaving_held(
            &start(&["seerr", "navidrome", "solver", "tunnel", "reader"]),
            &holding_back()
        ),
        start(&["navidrome"])
    );
    assert_eq!(
        super::leaving_held(&Action::Up, &holding_back()),
        Action::Up
    );
}

#[test]
fn a_start_lemonfiber_chose_naming_only_held_back_services_stays_as_named() {
    assert_eq!(
        super::leaving_held(&start(&["seerr", "solver"]), &holding_back()),
        start(&["seerr", "solver"])
    );
}

#[test]
fn a_start_or_a_restart_naming_an_owed_service_is_refused_and_any_other_action_is_not() {
    let named = vec!["navidrome".to_owned(), "tunnel".to_owned()];
    for action in [Action::Start(named.clone()), Action::Restart(named.clone())] {
        assert_eq!(
            super::waiting(&action, &holding_back())
                .err()
                .map(|problem| problem.code),
            Some(crate::error::codes::stack::SERVICE_OWED),
            "{action:?}"
        );
    }
    for action in [
        Action::Up,
        Action::Start(vec!["navidrome".to_owned()]),
        Action::Stop(named),
    ] {
        assert!(
            super::waiting(&action, &holding_back()).is_ok(),
            "{action:?}"
        );
    }
}

#[test]
fn a_service_is_held_where_no_fence_or_no_egress_is_written_for_it_or_it_waits() {
    let project = holding_back();
    for held in ["solver", "seerr", "tunnel", "reader"] {
        assert!(super::held(&project, held), "{held}");
    }
    assert!(!super::held(&project, "navidrome"));
}

/// What `reader` waits for.
fn wanting() -> Vec<crate::model::Waiting> {
    vec![crate::model::Waiting {
        service: "reader".to_owned(),
        wants: vec![crate::model::Wanted::Secret {
            secret: "reader:key".to_owned(),
        }],
    }]
}

#[test]
fn a_start_or_a_restart_naming_a_service_waiting_for_a_value_is_refused_whoever_chose_it() {
    let named = vec!["navidrome".to_owned(), "reader".to_owned()];
    for action in [Action::Start(named.clone()), Action::Restart(named.clone())] {
        let refused = super::gated(&action, &holding_back(), wanting).err();
        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(crate::error::codes::stack::SERVICE_WAITING),
            "{action:?}"
        );
        assert_eq!(
            refused.and_then(|problem| problem.detail).as_deref(),
            Some("reader waits for the secret reader:key"),
            "{action:?}"
        );
    }
    for action in [Action::Up, start(&["navidrome"]), Action::Stop(named)] {
        assert!(
            super::gated(&action, &holding_back(), wanting).is_ok(),
            "{action:?}"
        );
    }
}

#[test]
fn a_start_lemonfiber_chose_passes_once_it_leaves_out_what_waits_and_never_widens() {
    let project = holding_back();
    let left = super::leaving_held(&start(&["navidrome", "reader"]), &project);
    assert_eq!(left, start(&["navidrome"]));
    assert!(super::gated(&left, &project, wanting).is_ok());

    let only = super::leaving_held(&start(&["reader"]), &project);
    assert_eq!(
        only,
        start(&["reader"]),
        "a start naming only what waits never names none"
    );
    assert_eq!(
        super::gated(&only, &project, wanting)
            .err()
            .map(|problem| problem.code),
        Some(crate::error::codes::stack::SERVICE_WAITING)
    );
}

#[test]
fn a_start_naming_a_service_no_fence_or_egress_is_written_for_is_refused_at_the_gate() {
    for (held, code) in [
        ("solver", crate::error::codes::stack::SERVICE_UNFENCED),
        ("seerr", crate::error::codes::stack::SERVICE_UNEGRESSED),
    ] {
        assert_eq!(
            super::gated(&start(&[held]), &holding_back(), Vec::new)
                .err()
                .map(|problem| problem.code),
            Some(code),
            "{held}"
        );
    }
}

#[test]
fn a_service_owed_a_proof_is_refused_as_owed_and_never_as_waiting() {
    assert!(super::valued(&start(&["tunnel"]), &holding_back(), Vec::new).is_ok());
}
