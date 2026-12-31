use super::{AfterRestore, OwedAfterRestore};
use crate::model::HouseholdRestored;

#[test]
fn what_is_owed_a_service_is_said_with_its_name() {
    for (wiring, credentials, said) in [
        (true, true, "Sonarr: its connections and its credentials"),
        (true, false, "Sonarr: its connections"),
        (false, true, "Sonarr: its credentials"),
    ] {
        let owed = OwedAfterRestore {
            service: Some("sonarr".to_owned()),
            name: "Sonarr".to_owned(),
            wiring,
            credentials,
        };
        assert_eq!(owed.said(), said);
    }
}

#[test]
fn whom_a_start_kept_out_is_told_beside_what_else_it_did() {
    let after = AfterRestore {
        undone: vec!["Docker did not say".to_owned()],
        ..AfterRestore::default()
    };
    assert_eq!(AfterRestore::telling(None, None), None);
    let alone = AfterRestore::telling(Some(after.clone()), None);
    assert_eq!(alone.as_ref(), Some(&after));

    let household = HouseholdRestored {
        invite_again: vec!["Dirk".to_owned()],
        ..HouseholdRestored::default()
    };
    let told = AfterRestore::telling(None, Some(household.clone()));
    assert_eq!(
        told.and_then(|one| one.household).as_ref(),
        Some(&household)
    );
    let both = AfterRestore::telling(Some(after.clone()), Some(household.clone()));
    let expected = AfterRestore {
        household: Some(household),
        ..after
    };
    assert_eq!(both, Some(expected));
}
