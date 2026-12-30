//! The store: a file a day for each target, appended to, cut back to its last whole block,
//! measured and let go of once older than the days kept.

use std::collections::BTreeMap;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_manifest::Date;
use lemonfiber_metrics::labels::Labels;

use super::super::store::{self, Open};

fn on(day: &str) -> Date {
    Date::parse(day).unwrap_or_else(|| unreachable!())
}

fn sample(value: f64) -> Vec<(Labels, f64, Option<i64>)> {
    vec![(
        Labels::from([("__name__".to_owned(), "m".to_owned())]),
        value,
        None,
    )]
}

#[test]
fn a_scrape_is_appended_and_a_block_cut_short_is_cut_back_before_the_next() {
    let kept = Scratch::new("metrics-appended");
    let today = on("2026-12-16");
    let mut open = Open::default();
    assert!(open
        .append(&kept, "one", today, 1_000, &sample(1.0))
        .is_ok());
    let file = kept.join("one").join("2026-12-16.lfm");
    let whole = std::fs::metadata(&file)
        .map(|meta| meta.len())
        .unwrap_or_default();
    let mut torn = std::fs::read(&file).unwrap_or_default();
    torn.extend([9, 0, 0]);
    let _ = std::fs::write(&file, &torn);

    let mut reopened = Open::default();
    assert!(reopened
        .append(&kept, "one", today, 31_000, &sample(2.0))
        .is_ok());
    assert!(
        std::fs::metadata(&file)
            .map(|meta| meta.len())
            .unwrap_or_default()
            > whole
    );
    let day = store::day(&kept, "one", today);
    assert_eq!(
        day.whole(),
        usize::try_from(
            std::fs::metadata(&file)
                .map(|meta| meta.len())
                .unwrap_or_default()
        )
        .unwrap_or_default()
    );
    assert_eq!(day.last_scrape(), Some(31_000));
    assert_eq!(
        store::day(&kept, "one", on("2026-12-15")).last_scrape(),
        None
    );
}

#[test]
fn a_day_that_cannot_be_written_is_read_again_from_its_file_at_the_next_scrape() {
    let kept = Scratch::new("metrics-unappended");
    let today = on("2026-12-16");
    let mut open = Open::default();
    assert!(open
        .append(&kept, "one", today, 1_000, &sample(1.0))
        .is_ok());
    let file = kept.join("one").join("2026-12-16.lfm");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::create_dir(&file);
    assert!(open
        .append(&kept, "one", today, 31_000, &sample(2.0))
        .is_err());
    let _ = std::fs::remove_dir(&file);
    assert!(open
        .append(&kept, "one", today, 61_000, &sample(3.0))
        .is_ok());
    assert_eq!(store::day(&kept, "one", today).last_scrape(), Some(61_000));
    let _ = std::fs::write(kept.join("two"), "");
    assert!(open
        .append(&kept, "two", today, 1_000, &sample(1.0))
        .is_err());
}

/// A file taken away while its day is held is not made again with what only the lost one
/// explains: that scrape is not kept, and the next begins the file anew.
#[test]
fn a_day_whose_file_was_taken_away_is_begun_anew_at_the_next_scrape() {
    let kept = Scratch::new("metrics-taken");
    let today = on("2026-12-16");
    let mut open = Open::default();
    let mut kept_at = |at_ms| {
        open.append(&kept, "one", today, at_ms, &sample(1.0))
            .is_ok()
    };
    let file = kept.join("one").join("2026-12-16.lfm");

    assert!(kept_at(1_000));
    assert!(std::fs::remove_file(&file).is_ok());
    assert!(!kept_at(31_000));
    assert!(!file.exists());
    assert!(kept_at(61_000));
    assert_eq!(store::day(&kept, "one", today).last_scrape(), Some(61_000));
    assert_eq!(store::day(&kept, "one", today).series().count(), 1);
}

#[test]
fn the_store_is_measured_and_its_days_past_those_kept_are_let_go() {
    let kept = Scratch::new("metrics-measured");
    let today = on("2026-12-16");
    for (target, day, bytes) in [
        ("one", "2026-12-16", 100),
        ("two", "2026-12-16", 50),
        ("one", "2026-12-10", 150),
        ("one", "2026-12-09", 1_000),
        ("one", "2026-11-01", 7),
    ] {
        let directory = kept.join(target);
        let _ = std::fs::create_dir_all(&directory);
        let _ = std::fs::write(directory.join(format!("{day}.lfm")), vec![0_u8; bytes]);
    }
    let _ = std::fs::write(kept.join("one").join("notes.txt"), "not a day");
    let _ = std::fs::write(kept.join("one").join("someday.lfm"), "not a day either");
    assert_eq!(store::bytes(&kept), 1_307);
    assert_eq!(store::projected(&kept, today, 30), 150 * 30);
    store::forget_older(&kept, today, 30);
    assert_eq!(store::bytes(&kept), 1_300);
    store::forget_older(&kept, today, 7);
    assert_eq!(store::bytes(&kept), 300);
    assert_eq!(
        store::projected(&Scratch::new("metrics-empty"), today, 30),
        0
    );
}

#[test]
fn the_store_says_whether_it_can_be_written_and_who_holds_it() {
    let kept = Scratch::new("metrics-writable");
    let store = kept.join("metrics");
    assert!(store::writable(&store));
    assert!(!store.join(".probe").exists());
    let file = kept.join("a-file");
    let _ = std::fs::write(&file, "");
    assert!(!store::writable(&file.join("metrics")));

    let held = store::held(&store);
    assert!(held.is_some());
    assert!(store::held(&store).is_none());
    drop(held);
    assert!(store::held(&store).is_some());

    assert_eq!(store::failed(&store), BTreeMap::new());
    let failed = BTreeMap::from([("one".to_owned(), "it did not answer".to_owned())]);
    store::keep_failed(&store, &failed);
    assert_eq!(store::failed(&store), failed);
}
