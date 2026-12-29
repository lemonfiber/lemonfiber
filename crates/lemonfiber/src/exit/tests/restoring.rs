//! What a restore exits with.

use lemonfiber_core::instant::Instant;

use super::*;

#[test]
fn a_restore_that_overwrote_nothing_is_not_reported_as_a_restore() {
    use lemonfiber_core::app::restore::{Preview, Report as Restored, Restoration};
    use lemonfiber_core::backup::{Manifest, Scope, SCHEMA};

    let would = Preview {
        crossing: None,
        keeps_first: None,
        unbacked: None,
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
        shown(settled(&Outcome::Restore(Restoration {
            rehearsed: false,
            would: would.clone(),
            data_location: None,
            done: None,
        }))),
        shown(std::process::ExitCode::from(VALIDATION))
    );
    assert_eq!(
        shown(settled(&Outcome::Restore(Restoration {
            rehearsed: false,
            would,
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
            }),
        }))),
        success()
    );
}
