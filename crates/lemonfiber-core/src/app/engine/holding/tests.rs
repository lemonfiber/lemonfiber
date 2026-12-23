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
