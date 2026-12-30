use std::time::Duration;

use super::*;

/// How long a second caller is given to change what a first one is changing.
const SECOND_CALLER: Duration = Duration::from_secs(1);

#[test]
fn a_change_the_journal_does_not_take_is_taken_back_and_made_again_is_journalled() {
    let ctx = machine("filters-journal-refused");
    let held = holding(Vec::new());
    assert!(std::fs::create_dir(journal_of(&ctx)).is_ok());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_err());
    assert!(rules(&ctx).is_empty());
    assert!(std::fs::remove_dir(journal_of(&ctx)).is_ok());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    assert_eq!(journal(&ctx).len(), 1);
}

#[test]
fn a_change_whose_run_ended_before_its_journal_entry_is_journalled_by_what_comes_next() {
    let ctx = machine("filters-crashed");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let made = journal(&ctx);
    let owed = std::fs::read_to_string(kept_at(&ctx))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .map(|mut record| {
            if let Some(fields) = record.as_object_mut() {
                fields.insert("owed".to_owned(), json!(made));
            }
            record.to_string()
        })
        .unwrap_or_default();

    assert!(std::fs::write(kept_at(&ctx), &owed).is_ok());
    let same = named(&ctx, "films");
    assert!(switched(&ctx, &same, true, Some(&held)).is_ok());
    assert_eq!(journal(&ctx), made);

    assert!(std::fs::write(kept_at(&ctx), &owed).is_ok());
    assert!(std::fs::remove_file(journal_of(&ctx)).is_ok());
    assert!(switched(&ctx, &same, true, Some(&held)).is_ok());
    assert_eq!(journal(&ctx), made);
}

#[test]
fn a_caller_changing_a_filter_waits_for_the_one_changing_it_and_each_is_answered_its_own() {
    let ctx = machine("filters-at-once");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let id = named(&ctx, "films").id;
    let (told, hears) = std::sync::mpsc::channel();
    let mut waited = false;
    let (first, second) = std::thread::scope(|scope| {
        let mut later = None;
        let first = changed(&ctx, (&id, None), false, &mut |filters| {
            let mut rule = filters.find(&id).map(|kept| kept.rule.clone());
            let one = Named {
                id: id.clone(),
                revision: None,
            };
            let (told, ctx) = (told.clone(), &ctx);
            later = Some(scope.spawn(move || {
                let came_to = switched(ctx, &one, false, None);
                let _ = told.send(());
                came_to
            }));
            waited = hears.recv_timeout(SECOND_CALLER).is_err();
            if let Some(rule) = rule.as_mut() {
                rule.priority = 7;
            }
            Ok(rule)
        });
        (first.ok(), later.and_then(|later| later.join().ok()))
    });
    assert!(waited, "the second caller changed it under the first");
    let left: Vec<(i32, bool, Option<String>)> = journal(&ctx)
        .into_iter()
        .filter_map(|change| match change.kind {
            Kind::Filtered {
                current: Some(rule),
                revision,
                ..
            } => Some((rule.priority, rule.enabled, revision)),
            _ => None,
        })
        .skip(1)
        .collect();
    let second = second.and_then(Result::ok).map(|(revision, _)| revision);
    assert_eq!(
        left,
        [(7, true, first.flatten()), (7, false, second.flatten())]
    );
}

#[test]
fn a_change_the_journal_does_not_hold_yet_is_in_the_history_and_can_be_undone() {
    let ctx = machine("filters-owed-read");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let made = journal(&ctx);
    let mut filters = kept(&ctx).unwrap_or_default();
    filters.owe(made.clone());
    assert!(crate::app::record::keep(Some(&kept_at(&ctx)), &filters).is_ok());
    assert!(std::fs::remove_file(journal_of(&ctx)).is_ok());

    let read = crate::app::history::history(&ctx).map(|read| read.changes.len());
    assert_eq!(read.ok(), Some(1));
    assert_eq!(crate::automations::with_owed(&ctx, &made), made);
    assert!(std::fs::write(kept_at(&ctx), "{").is_ok());
    assert!(crate::automations::with_owed(&ctx, &[]).is_empty());
}

#[test]
fn a_restored_record_gives_no_revision_out_again_for_something_else() {
    let ctx = machine("filters-restored");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let backup = std::fs::read(kept_at(&ctx)).unwrap_or_default();
    assert!(switched(&ctx, &named(&ctx, "films"), false, Some(&held)).is_ok());
    let read = named(&ctx, "films");
    assert!(std::fs::write(kept_at(&ctx), backup).is_ok());
    let mut other = drafted("films");
    other.priority = 9;
    assert!(saved(&ctx, &other, Some(&named(&ctx, "films")), Some(&held)).is_ok());
    assert_eq!(
        refusal(removed(&ctx, &read, Some(&held))),
        Some((announce::FILTER_CHANGED, None))
    );
}

#[test]
fn a_filter_with_nowhere_to_keep_it_or_its_journal_is_not_kept() {
    let held = holding(Vec::new());
    let mut nowhere = machine("filters-nowhere");
    nowhere.settings.env_file = None;
    assert!(saved(&nowhere, &drafted("films"), None, Some(&held)).is_err());
    let mut unrecorded = machine("filters-unrecorded");
    unrecorded.settings.stack_dir = None;
    assert!(saved(&unrecorded, &drafted("films"), None, Some(&held)).is_err());
    assert!(rules(&unrecorded).is_empty());
}

#[test]
fn a_record_or_a_journal_that_cannot_be_held_takes_no_change() {
    let held = holding(Vec::new());
    let mut unheld = machine("filters-record-unheld");
    let file = unheld.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(&file, "").is_ok());
    assert!(
        crate::app::recover::journalled(&file.join("journal.jsonl"), &journal_entry()).is_err()
    );
    unheld.settings.env_file = Some(file.join(".env"));
    assert!(saved(&unheld, &drafted("films"), None, Some(&held)).is_err());
}

#[test]
fn a_change_still_owed_to_a_journal_that_cannot_be_read_lets_no_other_be_made() {
    let ctx = machine("filters-owed-unread");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let record = std::fs::read_to_string(kept_at(&ctx)).unwrap_or_default();
    let entry = journal_entry();
    let owed = record.replacen('{', &format!("{{\"owed\":{},", json!(entry)), 1);
    assert!(std::fs::write(kept_at(&ctx), &owed).is_ok());
    assert!(std::fs::remove_file(journal_of(&ctx)).is_ok());
    assert!(std::fs::create_dir(journal_of(&ctx)).is_ok());
    assert!(switched(&ctx, &named(&ctx, "films"), false, Some(&held)).is_err());
    assert!(rules(&ctx).iter().all(|rule| rule.enabled));
}

/// One change, as the journal holds it.
fn journal_entry() -> Vec<Change> {
    vec![Change {
        at: crate::instant::Instant::from_seconds(1),
        operation: OPERATION.to_owned(),
        target: "films".to_owned(),
        kind: Kind::Filtered {
            id: "a".to_owned(),
            previous: None,
            current: None,
            revision: None,
        },
    }]
}
