use lemonfiber_contract::capabilities::stream::KEPT_OUT_MOST;

use super::{after_a_restore, before_a_restore, changed, handed, kept, Listing, Record};
use crate::app::Ctx;
use crate::app_keys::{DECLINE_APP, GATE_APP};

/// A machine keeping its configuration in a directory of its own.
fn machine(name: &str) -> (Ctx, std::path::PathBuf) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let config = scratch.path().to_path_buf();
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(config.join(".env")),
            ..crate::config::Settings::default()
        })
        .holding(scratch)
        .build();
    (ctx, config)
}

/// What `server` lists for the decline service.
fn listing(server: &str, keys: &[&str]) -> Listing {
    Listing {
        server: server.to_owned(),
        keys: keys
            .iter()
            .map(|key| (DECLINE_APP, (*key).to_owned()))
            .collect(),
    }
}

/// Each key of `record`, with whether a server lists it.
fn known(record: &Record) -> Vec<(&str, bool)> {
    record
        .keys
        .iter()
        .map(|one| (one.key.as_str(), one.listed))
        .collect()
}

#[test]
fn a_key_a_server_lists_no_more_is_remembered_and_said_to_be_at_none() {
    let mut record = Record::default();
    record.kept_already(&["unknown".to_owned()]);
    record.read(&listing("one", &["old"]));
    record.read(&listing("two", &["other"]));
    record.read(&listing("one", &["new"]));
    record.kept_already(&["old".to_owned()]);

    assert_eq!(
        known(&record),
        vec![
            ("unknown", false),
            ("old", false),
            ("other", true),
            ("new", true)
        ]
    );
    assert_eq!(record.hashes(), vec!["new", "old", "other", "unknown"]);
    assert!(record.may_hold("one", DECLINE_APP) && record.may_hold("two", DECLINE_APP));
    assert!(!record.may_hold("one", GATE_APP) && !record.may_hold("three", DECLINE_APP));
}

/// Where there are more than the guard keeps out, one no server lists goes before any that
/// one lists, the oldest first, and how many went is said once.
#[test]
fn the_oldest_that_no_server_lists_is_let_go_of_first_and_that_is_said_once() {
    let (ctx, _) = machine("made-bounded");
    let many: Vec<String> = (0..KEPT_OUT_MOST).map(|one| format!("{one:04}")).collect();
    let filled = changed(&ctx, |record| {
        record.made(DECLINE_APP, "one", "in-use");
        for key in &many {
            record.made(DECLINE_APP, "two", key);
        }
        for one in &mut record.keys {
            one.listed = one.key == "in-use";
        }
        record.bounded();
    })
    .unwrap_or_default();

    assert_eq!(filled.keys.len(), KEPT_OUT_MOST);
    assert!(filled.hashes().contains(&"in-use".to_owned()));
    assert!(!filled.hashes().contains(&"0000".to_owned()));
    assert!(filled.hashes().contains(&"0001".to_owned()));
    assert!(filled
        .said_let_go()
        .is_some_and(|said| said.contains("and 1 older")));
    assert_eq!(kept(&ctx).said_let_go(), None);

    let mut listed = filled;
    for one in &mut listed.keys {
        one.listed = true;
    }
    listed.made(DECLINE_APP, "one", "newest");
    listed.bounded();
    assert_eq!(listed.keys.len(), KEPT_OUT_MOST);
    assert!(!listed.hashes().contains(&"in-use".to_owned()));
}

#[test]
fn what_was_remembered_before_a_restore_is_remembered_after_it_and_the_guard_is_owed() {
    let (ctx, config) = machine("made-restored");
    let remember = |keys: &'static [&'static str]| {
        changed(&ctx, |record| {
            *record = Record::default();
            record.read(&listing("one", keys));
        })
    };
    assert!(remember(&["before", "both"]).is_ok());
    let before = before_a_restore(&config);
    assert!(remember(&["both", "archived"]).is_ok());

    assert!(after_a_restore(&config, before, false).is_ok());

    let record = kept(&ctx);
    assert_eq!(
        known(&record),
        vec![("both", true), ("archived", true), ("before", false)]
    );
    assert!(record.owed);
    handed(&ctx);
    assert!(!kept(&ctx).owed);
}

#[test]
fn a_rehearsal_and_a_machine_with_no_configuration_write_nothing_down() {
    let (ctx, config) = machine("made-rehearsed");
    let mut nowhere = ctx.clone();
    nowhere.settings.env_file = None;
    for one in [ctx.rehearsing(), nowhere] {
        let now = changed(&one, |record| record.made(DECLINE_APP, "one", "key"));
        assert_eq!(now.map(|now| now.keys.len()), Ok(1));
    }
    assert!(!config.join(super::RECORD).exists());
}

#[test]
fn a_record_that_will_not_read_is_left_and_said() {
    let (ctx, config) = machine("made-unread");
    assert!(std::fs::write(config.join(super::RECORD), "not a record").is_ok());
    let said = changed(&ctx, |record| record.made(DECLINE_APP, "one", "key"))
        .err()
        .unwrap_or_default();
    assert!(said.contains("could not remember the keys"), "{said}");
    assert!(after_a_restore(&config, Record::default(), false).is_err());
}

/// A restore that brings no key and no guard leaves nothing behind; one that brings a guard
/// leaves it owed what it enforces, though no key is known.
#[test]
fn a_restore_with_no_key_is_written_down_only_where_a_guard_came_back() {
    for guarded in [false, true] {
        let (ctx, config) = machine(&format!("made-restored-bare-{guarded}"));
        assert!(after_a_restore(&config, Record::default(), guarded).is_ok());
        assert_eq!(config.join(super::RECORD).exists(), guarded);
        assert_eq!(kept(&ctx).owed, guarded);
    }
}
