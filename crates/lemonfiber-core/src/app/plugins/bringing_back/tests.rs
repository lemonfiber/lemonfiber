use super::said_left;
use crate::error::{Problem, Remedy};
use crate::model::Unchecked;

#[test]
fn a_put_back_start_says_what_it_did_not_start_and_each_part_it_left_unchecked() {
    let replaced = ["jellyfin".to_owned()];
    let unchecked = || {
        vec![Unchecked {
            service: "answering".to_owned(),
            adapter: "answering-adapter".to_owned(),
            why: "it did not answer".to_owned(),
        }]
    };

    let started = said_left(&replaced, Ok((true, unchecked())));
    let unstarted = said_left(&replaced, Ok((false, unchecked())));
    let refused = said_left(
        &replaced,
        Err(Box::new(Problem::new(
            crate::error::codes::stack::SERVICE_UNFENCED,
            "jellyfin was refused",
            "",
            Remedy::new("Start it"),
        ))),
    );

    assert_eq!(
        started
            .iter()
            .map(|one| (one.target.as_str(), one.because.as_str()))
            .collect::<Vec<_>>(),
        [(
            "answering",
            "who holds it could not be checked through answering-adapter, so it was left \
             running, as lemonfiber's record says it holds it: it did not answer"
        )]
    );
    assert_eq!(
        unstarted
            .iter()
            .map(|one| one.target.as_str())
            .collect::<Vec<_>>(),
        ["jellyfin", "answering"]
    );
    assert_eq!(
        refused
            .iter()
            .map(|one| (one.target.as_str(), one.because.as_str()))
            .collect::<Vec<_>>(),
        [("jellyfin", "jellyfin was refused")]
    );
}
