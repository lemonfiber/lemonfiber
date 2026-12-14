use crate::stack::compose::Action;

/// A project holding back one fenced and one egressing service.
fn holding_back() -> crate::project::Project {
    crate::project::Project {
        text: String::new(),
        topology: crate::topology::Topology::default(),
        unfenced: vec![("solver".to_owned(), crate::fence::Unfenced::Unaddressed)],
        unegressed: vec![("seerr".to_owned(), crate::egress::Unegressed::Unaddressed)],
        unrendered: Vec::new(),
        routes_out: std::collections::BTreeMap::new(),
    }
}

fn start(services: &[&str]) -> Action {
    Action::Start(services.iter().map(|one| (*one).to_owned()).collect())
}

#[test]
fn a_start_lemonfiber_chose_leaves_out_each_service_held_back_and_keeps_the_rest() {
    assert_eq!(
        super::leaving_held(&start(&["seerr", "navidrome", "solver"]), &holding_back()),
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
