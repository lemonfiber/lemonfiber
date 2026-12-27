use super::{carried, held_back};
use crate::egress::Unegressed;
use crate::project::Project;
use crate::stack::compose::Action;

fn project() -> Project {
    Project {
        text: String::new(),
        topology: crate::topology::Topology::default(),
        fences: std::collections::BTreeMap::new(),
        unfenced: Vec::new(),
        released_by: std::collections::BTreeMap::new(),
        unegressed: vec![("seerr".to_owned(), Unegressed::Unpinned)],
        unrendered: Vec::new(),
        routes_out: std::collections::BTreeMap::new(),
        owing: Vec::new(),
        waiting: Vec::new(),
    }
}

#[test]
fn a_start_of_everything_holds_a_service_no_egress_can_be_written_for_back_and_says_why() {
    assert_eq!(
        held_back(&Action::Up, &project()).ok(),
        Some(vec![Unegressed::Unpinned.why("seerr")])
    );
    assert_eq!(
        held_back(&Action::Start(vec!["other".to_owned()]), &project())
            .ok()
            .map(|said| said.len()),
        Some(1)
    );
}

#[test]
fn a_start_or_restart_naming_it_is_refused_naming_it_and_why() {
    for action in [
        Action::Start(vec!["seerr".to_owned()]),
        Action::Restart(vec!["other".to_owned(), "seerr".to_owned()]),
    ] {
        let refused = held_back(&action, &project()).err();
        assert!(
            refused.as_ref().is_some_and(|problem| problem.code
                == crate::error::codes::stack::SERVICE_UNEGRESSED
                && problem.summary.contains("seerr")
                && problem
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.contains("pins no image"))),
            "{refused:?}"
        );
    }
}

#[test]
fn a_start_naming_a_service_declaring_egress_starts_the_egress_written_beside_it() {
    let project = Project {
        routes_out: std::collections::BTreeMap::from([
            (
                "lookup".to_owned(),
                crate::ports::service::RouteOut {
                    proxy: Some(crate::egress::proxy("lookup-egress")),
                    ..crate::ports::service::RouteOut::default()
                },
            ),
            (
                "bare".to_owned(),
                crate::ports::service::RouteOut::default(),
            ),
        ]),
        ..project()
    };
    let named =
        |services: &[&str]| Action::Start(services.iter().map(|one| (*one).to_owned()).collect());
    assert_eq!(
        carried(&named(&["lookup", "other"]), &project),
        named(&["lookup", "other", "lookup-egress"])
    );
    assert_eq!(
        carried(&named(&["lookup", "lookup-egress"]), &project),
        named(&["lookup", "lookup-egress"])
    );
    assert_eq!(carried(&named(&["other"]), &project), named(&["other"]));
    assert_eq!(carried(&named(&["bare"]), &project), named(&["bare"]));
    assert_eq!(carried(&Action::Up, &project), Action::Up);
    assert_eq!(
        carried(&Action::Stop(vec!["lookup".to_owned()]), &project),
        Action::Stop(vec!["lookup".to_owned()])
    );
}
