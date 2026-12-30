use lemonfiber_core::model::{
    AfterRestore, CredentialState, OwedAfterRestore, RestoredCredential, Unmade,
};

use super::{after_restore, owed};

/// A credential of `name` in `state`, for `why`.
fn credential(name: &str, state: CredentialState, why: Option<&str>) -> RestoredCredential {
    RestoredCredential {
        credential: name.to_owned(),
        service: None,
        state,
        why: why.map(str::to_owned),
    }
}

#[test]
fn a_start_that_owed_nothing_says_nothing() {
    assert_eq!(after_restore(None).text(), "");
    assert_eq!(after_restore(Some(&AfterRestore::default())).text(), "");
    assert_eq!(owed(&[]).text(), "");
}

#[test]
fn what_a_start_did_after_a_restore_and_what_is_left_are_said() {
    let said = after_restore(Some(&AfterRestore {
        reconciled: vec!["SABnzbd into Sonarr".to_owned()],
        unmade: vec![Unmade {
            connection: "SABnzbd into Radarr".to_owned(),
            why: "it refused".to_owned(),
        }],
        credentials: vec![
            credential("Sonarr credential", CredentialState::Valid, None),
            credential("Radarr credential", CredentialState::Refused, Some("no")),
            credential(
                "Lidarr credential",
                CredentialState::NotKnown,
                Some("quiet"),
            ),
        ],
        undone: vec!["Docker did not say".to_owned()],
        owed: vec![OwedAfterRestore {
            service: Some("jellyfin".to_owned()),
            name: "Jellyfin".to_owned(),
            wiring: true,
            credentials: true,
        }],
        household: None,
    }))
    .text();

    for line in [
        "connected again after the restore: SABnzbd into Sonarr",
        "  SABnzbd into Radarr: it refused",
        "  Sonarr credential works\n",
        "  Radarr credential is refused: no",
        "  Lidarr credential is not known to work: quiet",
        "After the restore: Docker did not say",
        "  Jellyfin: its connections and its credentials",
        "lemonfiber up <form>",
    ] {
        assert!(said.contains(line), "{line:?} is not in:\n{said}");
    }
}

/// Whom a start kept out of the restored accounts is said with the rest of what it did.
#[test]
fn whom_a_start_kept_out_is_said_too() {
    let household = lemonfiber_core::model::HouseholdRestored {
        invite_again: vec!["Dirk".to_owned()],
        ..lemonfiber_core::model::HouseholdRestored::default()
    };
    let said = after_restore(Some(&AfterRestore {
        household: Some(household),
        ..AfterRestore::default()
    }))
    .text();
    assert!(said.contains("Dirk"), "{said}");
}
