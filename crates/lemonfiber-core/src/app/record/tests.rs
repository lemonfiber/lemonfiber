use super::{changed, keep, kept, read};
use std::collections::BTreeSet;

/// A scratch record path for one test.
fn scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::unmade(name).within("record.json")
}

#[test]
fn what_was_written_is_what_comes_back() {
    let path = scratch("round-trip");
    let mut written = BTreeSet::new();
    written.insert("one".to_owned());
    assert!(keep(Some(path.path()), &written).is_ok());
    assert_eq!(kept::<BTreeSet<String>>(Some(path.path())), written);
}

#[test]
fn a_record_that_is_not_there_reads_as_the_default() {
    // A machine with no history is not a fault; it is a machine with no
    // history.
    assert!(kept::<BTreeSet<String>>(Some(scratch("absent").path())).is_empty());
}

#[test]
fn a_record_that_will_not_parse_reads_as_the_default_rather_than_a_failure() {
    // The safe direction: a settled question is put again, or a fault's age is
    // forgotten. The alternative is refusing to run over a file nobody needs.
    let path = scratch("corrupt");
    assert!(keep(Some(path.path()), &BTreeSet::<String>::new()).is_ok());
    assert!(crate::config::store::write(&path, "not json at all").is_ok());
    assert!(kept::<BTreeSet<String>>(Some(path.path())).is_empty());
}

#[test]
fn nowhere_to_keep_it_reads_as_the_default_and_refuses_to_write() {
    // Reading and writing part company here, and deliberately: nothing to read
    // is ordinary, and nowhere to write is something the operator is owed.
    assert!(kept::<BTreeSet<String>>(None).is_empty());
    assert!(keep(None, &BTreeSet::<String>::new()).is_err());
}

#[test]
fn a_record_that_cannot_be_written_is_reported_rather_than_swallowed() {
    // A directory where the record would be written before it is moved into
    // place. Telling the operator something was remembered when it was not is the
    // failure worth avoiding here.
    let path = scratch("blocked");
    assert!(
        std::fs::create_dir_all(path.with_file_name("record.json.writing").join("held")).is_ok()
    );
    let refused = keep(Some(path.path()), &BTreeSet::<String>::new());
    assert!(
        refused.is_err_and(|problem| problem.summary.contains("could not be saved")),
        "the refusal is the write's"
    );
}

/// A record that cannot be read is not written over with the default it read as.
///
/// The value a caller writes back was worked out from that default, so writing it
/// would replace what the file still held. The file is left as it was.
#[test]
fn a_record_that_will_not_parse_is_not_written_over() {
    let path = scratch("damaged");
    assert!(crate::config::store::write(&path, "not json at all").is_ok());

    let refused = keep(Some(path.path()), &BTreeSet::<String>::new());
    assert!(refused.is_err(), "the write was refused");
    assert_eq!(
        std::fs::read_to_string(&*path).ok().as_deref(),
        Some("not json at all"),
        "and the file is as it was"
    );
}

/// A record there and unreadable is not written over either.
#[test]
fn a_record_that_cannot_be_read_is_not_written_over() {
    let path = scratch("unreadable");
    // A directory with something in it where the record is: it cannot be read as a
    // file, and a write refusing it is what is asked.
    assert!(std::fs::create_dir_all(path.join("held")).is_ok());
    let refused = keep(Some(path.path()), &BTreeSet::<String>::new());
    assert!(
        refused.is_err_and(|problem| problem.summary.contains("could not be read")),
        "the refusal is the unreadable record's"
    );
}

#[test]
fn a_record_read_for_an_answer_is_the_default_where_absent_and_refused_where_unreadable() {
    let absent = scratch("read-absent");
    assert_eq!(
        read::<BTreeSet<String>>(Some(absent.path())).ok(),
        Some(BTreeSet::new())
    );
    assert_eq!(read::<BTreeSet<String>>(None).ok(), Some(BTreeSet::new()));

    let file = scratch("read-beneath-a-file");
    if let Some(parent) = file.path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(file.path(), "not a directory");
    let beneath = file.path().join("record.json");
    let refused = read::<BTreeSet<String>>(Some(&beneath)).err();
    let named = beneath.display().to_string();
    assert!(refused.is_some_and(|problem| problem.summary.contains(&named)));

    let damaged = scratch("read-damaged");
    assert!(keep(Some(damaged.path()), &BTreeSet::<String>::new()).is_ok());
    let _ = std::fs::write(damaged.path(), "{ not json");
    assert!(read::<BTreeSet<String>>(Some(damaged.path())).is_err());
}

/// A context keeping its records in `scratch`.
fn keeping_in(scratch: &lemonfiber_fixtures::scratch::Scratch) -> crate::app::Ctx {
    let _ = std::fs::create_dir_all(scratch);
    crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(scratch.join(".env")),
            ..crate::config::Settings::default()
        })
        .build()
}

/// What another act wrote is what is changed, and a record left as it was is not written.
#[test]
fn a_change_is_made_to_the_record_as_it_stands() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("record-changed");
    let ctx = keeping_in(&scratch);
    for each in ["one", "two"] {
        let said = changed(&ctx, "record.json", &mut |held: &mut BTreeSet<String>| {
            held.insert(each.to_owned());
        });
        assert!(said.is_ok());
    }
    let record = scratch.join("record.json");
    assert!(std::fs::write(&record, r#"[ "one", "two" ]"#).is_ok());

    let mut left = Vec::new();
    let said = changed(&ctx, "record.json", &mut |held: &mut BTreeSet<String>| {
        left.extend(held.iter().cloned());
    });

    assert!(said.is_ok());
    assert_eq!(left, ["one", "two"]);
    assert_eq!(
        std::fs::read_to_string(&record).unwrap_or_default(),
        r#"[ "one", "two" ]"#
    );
}

/// With nowhere to keep it, nothing to hold it by, or a record that cannot be read, nothing
/// is changed and it says so.
#[test]
fn a_record_that_cannot_be_held_or_read_is_not_changed() {
    let change = |ctx: &crate::app::Ctx| {
        changed(ctx, "record.json", &mut |held: &mut BTreeSet<String>| {
            held.insert("one".to_owned());
        })
    };
    let nowhere = crate::test_support::a_context()
        .settings(crate::config::Settings::default())
        .build();
    assert!(change(&nowhere).is_err());

    let unheld = lemonfiber_fixtures::scratch::Scratch::named("record-unheld");
    let ctx = keeping_in(&unheld);
    assert!(std::fs::create_dir_all(unheld.join("record.json.lock")).is_ok());
    assert!(change(&ctx).is_err());
    assert!(!unheld.join("record.json").exists());

    let damaged = lemonfiber_fixtures::scratch::Scratch::named("record-damaged");
    let ctx = keeping_in(&damaged);
    assert!(std::fs::write(damaged.join("record.json"), "not json").is_ok());
    assert!(change(&ctx).is_err());
    assert_eq!(
        std::fs::read_to_string(damaged.join("record.json")).unwrap_or_default(),
        "not json"
    );
}
