use super::held_back;
use crate::fence::{Covered, Unfenced};
use crate::project::Project;
use crate::stack::compose::Action;

fn project() -> Project {
    Project {
        text: String::new(),
        topology: crate::topology::Topology::default(),
        fences: std::collections::BTreeMap::new(),
        guards: Vec::new(),
        unfenced: vec![("solver".to_owned(), Unfenced::Unaddressed)],
        unegressed: Vec::new(),
        unrendered: Vec::new(),
        routes_out: std::collections::BTreeMap::new(),
        owing: Vec::new(),
        waiting: Vec::new(),
    }
}

#[test]
fn a_start_of_everything_holds_a_service_no_fence_can_be_written_for_back_and_says_why() {
    assert_eq!(
        held_back(&Action::Up, &project()).ok(),
        Some(vec![Unfenced::Unaddressed.why("solver")])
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
        Action::Start(vec!["solver".to_owned()]),
        Action::Restart(vec!["other".to_owned(), "solver".to_owned()]),
    ] {
        let refused = held_back(&action, &project()).err();
        assert!(
            refused.as_ref().is_some_and(|problem| problem.code
                == crate::error::codes::stack::SERVICE_UNFENCED
                && problem.summary.contains("solver")
                && problem
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.contains("host are not known"))
                && problem
                    .remedies
                    .iter()
                    .any(|remedy| remedy.action == crate::fence::asking::UNMAPPED)),
            "{refused:?}"
        );
    }
}

#[test]
fn a_start_naming_a_service_whose_image_covers_the_waiting_program_is_refused_with_the_cure() {
    let covered = Unfenced::Covered(Covered {
        plugin: Some("theirs".to_owned()),
        path: "/config".to_owned(),
        to: "/lemonfiber".to_owned(),
    });
    let mut project = project();
    project.unfenced = vec![("solver".to_owned(), covered)];

    let refused = held_back(&Action::Start(vec!["solver".to_owned()]), &project).err();

    let said = refused.map(|problem| {
        let remedy = problem
            .remedies
            .first()
            .map(|remedy| remedy.action.clone())
            .unwrap_or_default();
        [
            problem.summary,
            problem.meaning,
            problem.detail.unwrap_or_default(),
            remedy,
        ]
    });
    let expected = [
        "solver was not started: its image leads /config",
        "Nothing else was stopped, and no setting allows it",
        "leads /config to /lemonfiber",
        "lemonfiber plugin remove theirs",
    ];
    assert!(
        said.as_ref().is_some_and(|said| said
            .iter()
            .zip(expected)
            .all(|(said, expected)| said.contains(expected))),
        "{said:?}"
    );
}
