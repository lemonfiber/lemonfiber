use super::refused;
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::model::{FirstStart, Unclaimed, Unstopped};

/// A first start that could not claim `service` through `adapter`, for `why`.
fn unclaimed(service: &str, adapter: &str, why: &str) -> FirstStart {
    FirstStart {
        unclaimed: vec![Unclaimed {
            service: service.to_owned(),
            adapter: adapter.to_owned(),
            why: why.to_owned(),
        }],
        ..FirstStart::default()
    }
}

#[test]
fn a_first_start_that_claimed_everything_it_started_refuses_nothing() {
    assert!(refused(&FirstStart::default()).is_ok());
}

#[test]
fn a_part_left_unclaimed_refuses_naming_it_its_adapter_and_why() {
    let problem = refused(&unclaimed(
        "trackarr",
        "trackarr-adapter",
        "nobody holds it",
    ))
    .err();

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert_eq!(
        problem.as_ref().map(|one| one.summary.as_str()),
        Some("trackarr could not be claimed when it first started, so it was stopped again")
    );
    assert_eq!(
        problem.and_then(|one| one.detail),
        Some("trackarr, claimed through trackarr-adapter: nobody holds it".to_owned())
    );
}

#[test]
fn a_part_left_unclaimed_that_could_not_be_stopped_is_named_still_running() {
    let mut first = unclaimed("trackarr", "trackarr-adapter", "nobody holds it");
    first.unstopped = vec![Unstopped {
        service: "trackarr".to_owned(),
        because: "the engine is gone".to_owned(),
    }];

    let detail = refused(&first).err().and_then(|one| one.detail);

    assert_eq!(
        detail,
        Some(
            "trackarr, claimed through trackarr-adapter: nobody holds it; trackarr is still \
             running, though it was to be stopped again: the engine is gone"
                .to_owned()
        )
    );
}
