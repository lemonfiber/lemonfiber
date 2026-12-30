use super::*;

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
                fields.insert("owed".to_owned(), json!(made.first()));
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
fn two_callers_changing_one_filter_at_once_are_each_answered_with_what_they_left() {
    let ctx = machine("filters-at-once");
    let held = holding(Vec::new());
    assert!(saved(&ctx, &drafted("films"), None, Some(&held)).is_ok());
    let id = named(&ctx, "films").id;
    let switching = |enabled: bool| {
        let one = Named {
            id: id.clone(),
            revision: None,
        };
        (0..20)
            .filter_map(|_| switched(&ctx, &one, enabled, Some(&held)).ok())
            .map(|(revision, _)| (enabled, revision))
            .collect::<Vec<_>>()
    };
    let answered = std::thread::scope(|scope| {
        let on = scope.spawn(|| switching(true));
        let off = scope.spawn(|| switching(false));
        [on.join(), off.join()]
    });
    let left: Vec<(bool, Option<String>)> = journal(&ctx)
        .into_iter()
        .filter_map(|change| match change.kind {
            Kind::Filtered {
                current: Some(rule),
                revision,
                ..
            } => Some((rule.enabled, revision)),
            _ => None,
        })
        .collect();
    let answered: Vec<_> = answered.into_iter().flatten().flatten().collect();
    assert_eq!(answered.len(), 40);
    assert!(answered.iter().all(|one| left.contains(one)));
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
fn a_record_of_the_filters_that_cannot_be_read_is_not_written_over_by_an_undo() {
    let ctx = machine("filters-damaged");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let at = env.with_file_name(crate::config::paths::ANNOUNCE_FILTERS);
    assert!(std::fs::write(&at, "{").is_ok());
    assert!(refiltered(&env, "a", None, None).is_err());
    assert_eq!(std::fs::read_to_string(&at).ok().as_deref(), Some("{"));
    assert!(std::fs::remove_file(&at).is_ok());
    assert!(std::fs::create_dir(&at).is_ok());
    assert!(refiltered(&env, "a", None, None).is_err());
}

#[test]
fn an_undo_that_cannot_hold_the_record_puts_nothing_back() {
    let ctx = machine("filters-unheld");
    let file = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(&file, "").is_ok());
    assert!(refiltered(&file.join(".env"), "a", None, None).is_err());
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
    let owed = record.replacen('{', &format!("{{\"owed\":{},", json!(entry.first())), 1);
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
