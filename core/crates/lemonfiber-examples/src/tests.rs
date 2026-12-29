use super::{finished, Seen};
use crate::world::World;

#[test]
fn a_gathering_that_met_nothing_wrong_keeps_what_it_saw() {
    assert!(finished(Seen::default(), &[("the reads", Some(()))]).is_ok());
}

#[test]
fn a_step_that_stopped_short_is_named_rather_than_missing_unseen() {
    let said = finished(
        Seen::default(),
        &[("the reads", Some(())), ("the actions", None)],
    )
    .err();
    assert_eq!(said, Some(vec!["the actions stopped short".to_owned()]));
}

#[test]
fn an_answer_that_is_a_problem_or_no_json_is_a_fault_and_one_that_reads_is_kept() {
    let world = World::named("faults");
    let mut seen = Seen::default();
    let answers: [Result<Option<String>, &str>; 3] = [
        Err("refused"),
        Ok(Some("not json".to_owned())),
        Ok(Some(r#"{"kind": "said"}"#.to_owned())),
    ];
    for answered in answers {
        seen.dispatched(&world, answered);
    }

    assert!(seen.examples.kinds.contains_key("said"));
    let faults = finished(seen, &[]).err().unwrap_or_default();
    let endings: Vec<bool> = faults
        .iter()
        .zip([
            "answered \"refused\"",
            "answered what does not read as JSON",
        ])
        .map(|(fault, ending)| fault.ends_with(ending))
        .collect();
    assert_eq!(endings, [true, true], "{faults:?}");
}
