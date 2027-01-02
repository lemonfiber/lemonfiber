use super::{NOT_ANSWERING, State, unreached};
use crate::ports::service::Failure;

/// A connection is left in the state its service's failure calls for, and a credential refused
/// earlier is said to have been refused and not asked about again.
#[test]
fn each_failure_leaves_a_connection_in_the_state_it_calls_for() {
    let service = || "sonarr".to_owned();

    assert_eq!(
        unreached(&Failure::Unavailable { service: service() }),
        State::Skipped {
            reason: NOT_ANSWERING.to_owned()
        }
    );
    assert_eq!(
        unreached(&Failure::Unauthorised { service: service() }),
        State::Failed {
            detail: "sonarr refused the credential".to_owned()
        }
    );
    let remembered = unreached(&Failure::Remembered { service: service() });
    assert!(
        matches!(&remembered, State::Failed { detail }
            if detail.starts_with("sonarr refused the credential earlier and was not asked again")),
        "{remembered:?}"
    );
}
