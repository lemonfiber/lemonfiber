//! Who is taken out of the household, and what a restore says of who and what comes back.

use lemonfiber_core::app::restore::{
    Differs, Outcome as Came, ReturnKind, Returned, Returning, Was,
};
use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{
    Choice, HouseholdChoice, HouseholdForetold, HouseholdRemoval, HouseholdToldBy, Revoked,
};

/// Somebody kept out before the media server starts, until its offer is answered.
pub(super) fn a_choice() -> Outcome {
    Outcome::HouseholdChoice(HouseholdChoice {
        rehearsed: false,
        name: Some("ana".to_owned()),
        names: Vec::new(),
        kept_out: Vec::new(),
        role_ended: Vec::new(),
        choice: Choice::KeepOut,
        done: false,
        said: "ana comes back with the backup.".to_owned(),
        offer: "00000000".to_owned(),
        next: "lemonfiber up".to_owned(),
    })
}

/// A media server that is asked who is in the household.
pub(super) fn foretold() -> HouseholdForetold {
    HouseholdForetold {
        kept_out: HouseholdToldBy::Asked,
        noted: vec!["Bea".to_owned()],
        why: None,
        administrator: None,
        untried: None,
    }
}

/// A permission taken away since the backup, which stays out.
pub(super) fn staying_out() -> Returning {
    Returning {
        kind: ReturnKind::Permissions,
        differs: Differs::Yes,
        outcome: Came::StaysOut,
        names: vec![Returned {
            name: "SONARR_API_KEY@charts".to_owned(),
            was: Was::Removed,
        }],
        count: None,
        why: None,
    }
}

/// Somebody taken out of the household, until its offer is answered.
pub(super) fn a_leaver() -> Outcome {
    Outcome::Removal(HouseholdRemoval {
        rehearsed: false,
        name: "ana".to_owned(),
        confirmed: false,
        offer: "00000000-00000000-00000000".to_owned(),
        requests: 1,
        asks_through_the_request_service: true,
        revoked: Revoked::Nothing,
        watch_history: "Their watch history goes with the account, and cannot be got back."
            .to_owned(),
        findings: Vec::new(),
    })
}
