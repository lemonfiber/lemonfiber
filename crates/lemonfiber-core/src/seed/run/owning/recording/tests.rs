use super::super::FIELD;
use super::{open, ours, record_ours, recorded_ours, reread, ELSEWHERE, OPEN};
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
fn a_record_naming_no_install_holds_for_every_install() {
    let mut baseline = Baseline::new();
    baseline.record("part", FIELD, "ours", Instant::from_seconds(50));
    let mut unstamped = Baseline::new();
    record_ours(&mut unstamped, ("part", None), Instant::from_seconds(50));

    for recorded in [&baseline, &unstamped] {
        assert!(ours(recorded, "part", None));
        assert!(ours(recorded, "part", MADE));
        assert!(ours(recorded, "part", REMADE));
    }
    assert!(!ours(&Baseline::new(), "part", None));
}

#[test]
fn a_record_written_before_its_plugin_was_updated_and_naming_no_install_still_holds() {
    let mut baseline = Baseline::new();
    baseline.record("part", FIELD, "ours", Instant::from_seconds(50));
    baseline.record("part", FIELD, "ours", Instant::from_seconds(250));
    assert_eq!(
        baseline.entry("part", FIELD).map(|record| record.at),
        Some(Instant::from_seconds(50)),
        "a later seed keeps when it was first written"
    );

    assert!(ours(&baseline, "part", REMADE));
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

#[test]
fn a_record_naming_no_install_is_written_under_the_install_its_part_is_first_read_ours_under() {
    let mut baseline = Baseline::new();
    baseline.record("part", FIELD, "ours", Instant::from_seconds(50));
    let mut unknown = baseline.clone();

    let stamped = reread(
        &mut baseline,
        ("part", MADE, Instant::from_seconds(150)),
        Some(&Ok(Owner::Ours)),
    );
    let unstamped = reread(
        &mut unknown,
        ("part", None, Instant::from_seconds(150)),
        Some(&Ok(Owner::Ours)),
    );

    assert!(stamped);
    assert!(ours(&baseline, "part", MADE));
    assert!(!ours(&baseline, "part", REMADE), "it now names the install");
    assert!(!unstamped, "with no install known there is nothing to name");
    assert!(ours(&unknown, "part", REMADE));
}

/// That somebody else holds a part is recorded while its adapter says so, and no longer once it
/// says that nobody does.
#[test]
fn a_part_somebody_else_held_is_recorded_so_until_it_says_otherwise() {
    let mut baseline = Baseline::new();
    let at = Instant::from_seconds(150);
    for (owner, held) in [(Owner::Theirs, true), (Owner::Open, false)] {
        assert!(reread(&mut baseline, ("part", MADE, at), Some(&Ok(owner))));
        assert_eq!(baseline.expected("part", ELSEWHERE).is_some(), held);
        assert!(!reread(&mut baseline, ("part", MADE, at), Some(&Ok(owner))));
    }
}

/// That a part is open is recorded apart from who holds it: it stays so when somebody else comes to
/// hold it, speaks for its own install alone, and goes once nobody owns it.
#[test]
fn a_part_left_open_is_recorded_so_apart_from_who_holds_it() {
    let at = Instant::from_seconds(150);
    let mut baseline = Baseline::new();
    record_ours(&mut baseline, ("part", MADE), at);

    assert!(reread(
        &mut baseline,
        ("part", MADE, at),
        Some(&Ok(Owner::Theirs))
    ));
    assert!(open(&baseline, "part", MADE) && !ours(&baseline, "part", MADE));
    assert!(!open(&baseline, "part", REMADE));
    assert!(baseline.expected("part", ELSEWHERE).is_some());

    assert!(reread(
        &mut baseline,
        ("part", MADE, at),
        Some(&Ok(Owner::Open))
    ));
    assert!(!open(&baseline, "part", MADE));
    assert_eq!(baseline.expected("part", OPEN), None);

    reread(&mut baseline, ("part", MADE, at), Some(&Ok(Owner::Theirs)));
    assert!(!open(&baseline, "part", MADE), "a closed one stays closed");
}
