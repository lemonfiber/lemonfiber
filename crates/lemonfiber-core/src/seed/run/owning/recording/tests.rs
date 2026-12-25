use super::super::FIELD;
use super::{ours, record_ours, recorded_ours, reread};
use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::ports::service::Owner;

/// The moment the part's plugin was installed.
const MADE: Option<Instant> = Some(Instant::from_seconds(100));

/// The moment it was installed again.
const REMADE: Option<Instant> = Some(Instant::from_seconds(200));

#[test]
fn a_part_is_lemonfibers_only_under_the_install_it_was_claimed_under() {
    let mut baseline = Baseline::new();
    record_ours(&mut baseline, ("part", MADE), Instant::from_seconds(150));

    assert!(ours(&baseline, "part", MADE));
    assert!(!ours(&baseline, "part", REMADE));
    assert!(!ours(&baseline, "part", None));
    assert!(recorded_ours(&baseline, "part"));
}

#[test]
fn a_record_naming_no_install_holds_only_for_an_install_made_before_it_or_naming_none() {
    let mut baseline = Baseline::new();
    baseline.record("part", FIELD, "ours", Instant::from_seconds(150));
    let mut unstamped = Baseline::new();
    record_ours(&mut unstamped, ("part", None), Instant::from_seconds(150));

    for recorded in [&baseline, &unstamped] {
        assert!(ours(recorded, "part", None));
        assert!(ours(recorded, "part", MADE));
        assert!(!ours(recorded, "part", REMADE));
    }
    assert!(!ours(&Baseline::new(), "part", None));
}

#[test]
fn a_part_read_as_lemonfibers_under_a_new_install_is_recorded_under_it() {
    let mut baseline = Baseline::new();
    record_ours(&mut baseline, ("part", MADE), Instant::from_seconds(150));

    let again = reread(
        &mut baseline,
        ("part", MADE, Instant::from_seconds(170)),
        Some(&Ok(Owner::Ours)),
    );
    let moved = reread(
        &mut baseline,
        ("part", REMADE, Instant::from_seconds(250)),
        Some(&Ok(Owner::Ours)),
    );

    assert!(!again);
    assert!(moved);
    assert!(ours(&baseline, "part", REMADE));
    assert!(!ours(&baseline, "part", MADE));
}

#[test]
fn a_part_recorded_under_another_install_and_found_open_is_recorded_not_lemonfibers() {
    let mut baseline = Baseline::new();
    record_ours(&mut baseline, ("part", MADE), Instant::from_seconds(150));

    let changed = reread(
        &mut baseline,
        ("part", REMADE, Instant::from_seconds(250)),
        Some(&Ok(Owner::Open)),
    );

    assert!(changed);
    assert!(!recorded_ours(&baseline, "part"));
}
