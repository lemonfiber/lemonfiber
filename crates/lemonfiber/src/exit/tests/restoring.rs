//! What a restore exits with.

use lemonfiber_core::instant::Instant;

use super::*;

#[test]
fn a_restore_that_overwrote_nothing_is_not_reported_as_a_restore() {
    use lemonfiber_core::app::restore::{Preview, Report as Restored, Restoration};
    use lemonfiber_core::backup::{Manifest, Scope, SCHEMA};
    use lemonfiber_core::model::{HouseholdRestored, HouseholdShut};

    let would = Preview {
        crossing: None,
        keeps_first: None,
        unbacked: None,
        returns: Vec::new(),
        household: None,
        manifest: Manifest {
            releases: Vec::new(),
            schema: SCHEMA,
            product_version: "0.7.0".to_owned(),
            created_at: Instant::from_seconds(1_785_369_600),
            data_root: "/srv/media".to_owned(),
            scope: Scope::WholeStack,
            sensitive: true,
            members: Vec::new(),
        },
        downgrade: false,
        relocation: None,
        agreement: "5c3a1d20".to_owned(),
    };
    assert_eq!(
        shown(settled(&Outcome::Restore(Box::new(Restoration {
            rehearsed: false,
            would: would.clone(),
            data_location: None,
            done: None,
        })))),
        shown(std::process::ExitCode::from(VALIDATION))
    );
    let ended = |household| {
        shown(settled(&Outcome::Restore(Box::new(Restoration {
            rehearsed: false,
            would: would.clone(),
            data_location: None,
            done: Some(Restored {
                scope: Scope::WholeStack,
                from_version: "0.7.0".to_owned(),
                relocated: None,
                keys_again: Vec::new(),
                claims_revoked: Vec::new(),
                set_aside: Vec::new(),
                raised: Vec::new(),
                earlier: Vec::new(),
                undeleted: Vec::new(),
                restarted: Vec::new(),
                outdated: Vec::new(),
                core_keys: Vec::new(),
                stranded: Vec::new(),
                give_back: Vec::new(),
                core_keys_unread: None,
                kept_first: None,
                nothing_leads_back: false,
                household,
            }),
        }))))
    };
    let shut = HouseholdShut {
        why: "somebody may be in it still".to_owned(),
        remedy: "Run lemonfiber up".to_owned(),
        stuck: Vec::new(),
    };
    assert_eq!(ended(HouseholdRestored::default()), success());
    assert_eq!(
        ended(HouseholdRestored {
            household_shut: Some(shut),
            ..HouseholdRestored::default()
        }),
        shown(std::process::ExitCode::from(FAILURE))
    );
}

/// Where whoever left the household could not be kept out, the media server stays stopped, so
/// neither the restore nor a start after it reads as done.
#[test]
fn a_media_server_that_stays_stopped_is_a_failure() {
    use lemonfiber_core::model::{AfterRestore, HouseholdRestored, HouseholdShut};

    let shut = HouseholdRestored {
        household_shut: Some(HouseholdShut {
            why: "somebody may be in it still".to_owned(),
            remedy: "Run lemonfiber up".to_owned(),
            stuck: Vec::new(),
        }),
        ..HouseholdRestored::default()
    };
    let started = |household: HouseholdRestored| {
        let mut report = lifecycle(Some(0));
        report.after_restore = Some(AfterRestore {
            household: Some(household),
            ..AfterRestore::default()
        });
        shown(settled(&Outcome::from(report)))
    };
    assert_eq!(started(HouseholdRestored::default()), success());
    assert_eq!(started(shut), shown(std::process::ExitCode::from(FAILURE)));
}

/// A choice for somebody a restore brought back waits for its offer, and is done under it.
#[test]
fn a_choice_that_waits_for_its_offer_is_told_apart_from_one_that_is_made() {
    use lemonfiber_core::model::{Choice, HouseholdChoice};

    let ended = |done| {
        shown(settled(&Outcome::HouseholdChoice(HouseholdChoice {
            rehearsed: false,
            name: Some("Bea".to_owned()),
            names: Vec::new(),
            kept_out: Vec::new(),
            role_ended: Vec::new(),
            choice: Choice::KeepOut,
            done,
            said: String::new(),
            offer: "00000000".to_owned(),
            next: "lemonfiber up".to_owned(),
        })))
    };
    assert_eq!(
        ended(false),
        shown(std::process::ExitCode::from(VALIDATION))
    );
    assert_eq!(ended(true), success());
}

/// How far a copy is, is read and never a failure.
#[test]
fn reading_how_far_a_copy_is_succeeds() {
    let copying = Outcome::Copying(lemonfiber_core::copying::Copying::default());
    assert_eq!(shown(settled(&copying)), success());
}
