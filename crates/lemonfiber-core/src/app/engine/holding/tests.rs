use crate::stack::compose::Action;

/// A project holding back one fenced, one egressing and one owed service, one held with
/// the owed one, one waiting for a value only the operator gives and one held beside it.
pub(in crate::app::engine) fn holding_back() -> crate::project::Project {
    crate::project::Project {
        text: String::new(),
        topology: crate::topology::Topology::default(),
        fences: std::collections::BTreeMap::new(),
        unfenced: vec![("solver".to_owned(), crate::fence::Unfenced::Unaddressed)],
        unegressed: vec![("seerr".to_owned(), crate::egress::Unegressed::Unaddressed)],
        unrendered: Vec::new(),
        routes_out: std::collections::BTreeMap::new(),
        owing: vec!["tunnel".to_owned(), "tunnel-beside".to_owned()],
        waiting: vec![
            "tunnel".to_owned(),
            "tunnel-beside".to_owned(),
            "reader".to_owned(),
            "reader-beside".to_owned(),
        ],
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
fn a_service_is_held_where_no_fence_or_no_egress_is_written_for_it_or_it_waits() {
    let project = holding_back();
    for held in [
        "solver",
        "seerr",
        "tunnel",
        "tunnel-beside",
        "reader",
        "reader-beside",
    ] {
        assert!(super::held(&project, held), "{held}");
    }
    assert!(!super::held(&project, "navidrome"));
}

#[test]
fn a_start_lemonfiber_chose_passes_the_gate_once_it_leaves_out_what_is_held_and_never_widens() {
    use super::super::gate::{gated, Chooser};
    use super::super::registry::GivenUp;
    let project = holding_back();
    let left = super::leaving_held(&start(&["navidrome", "reader"]), &project);
    assert_eq!(left, start(&["navidrome"]));
    assert!(gated(
        &left,
        &project,
        Chooser::Leaving,
        &GivenUp::default(),
        Vec::new
    )
    .is_ok());

    let only = super::leaving_held(&start(&["reader"]), &project);
    assert_eq!(
        only,
        start(&["reader"]),
        "a start naming only what is held never names none"
    );
    assert_eq!(
        gated(
            &only,
            &project,
            Chooser::Leaving,
            &GivenUp::default(),
            Vec::new
        )
        .err()
        .map(|problem| problem.code),
        Some(crate::error::codes::stack::SERVICE_WAITING)
    );
}
