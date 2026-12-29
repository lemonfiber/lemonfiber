use std::sync::Arc;

use super::{begun, leaving, noted, stays};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::test_support::media::member;

/// A run that keeps its archives in a layout of its own.
fn machine() -> Ctx {
    let ctx = crate::test_support::a_context().build();
    keeping_apart(ctx, &Arc::new(FakeArchive::roomy()))
}

/// Whom `ctx` notes as taken out since `copied`.
fn since(ctx: &Ctx, copied: Instant) -> Vec<String> {
    let noted = noted(ctx).unwrap_or_default();
    noted.since(copied).map(|one| one.name.clone()).collect()
}

#[test]
fn whoever_is_taken_out_is_noted_until_they_stay_after_all() {
    let ctx = machine();
    let now = ctx.stamp();
    let later = Instant::from_seconds(now.seconds() + 1);

    begun(&ctx);
    assert!(noted(&ctx).is_ok_and(|one| one.reaches(now)));
    assert!(noted(&ctx).is_ok_and(|one| !one.reaches(Instant::from_seconds(1))));
    for _ in 0..2 {
        assert_eq!(leaving(&ctx, &member("b", "Bea", true)), None);
    }

    assert_eq!(since(&ctx, now), ["Bea"], "that very moment counts");
    assert!(since(&ctx, later).is_empty());
    stays(&ctx, "b");
    assert!(since(&ctx, now).is_empty());
}

#[test]
fn a_rehearsal_and_a_run_that_keeps_nothing_note_nobody() {
    let ctx = machine().rehearsing();
    assert_eq!(leaving(&ctx, &member("b", "Bea", true)), None);
    assert!(since(&ctx, Instant::from_seconds(1)).is_empty());
    let nowhere = crate::test_support::a_context().build();
    assert_eq!(leaving(&nowhere, &member("b", "Bea", true)), None);
}

#[test]
fn somebody_who_cannot_be_noted_is_said_and_never_taken_for_nobody() {
    let ctx = machine();
    let at = ctx.archives.as_ref().map(|kept| kept.paths.removed());
    let at = at.unwrap_or_default();
    let _ = at.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(&at, "{").is_ok());

    assert!(noted(&ctx).is_err());
    let said = leaving(&ctx, &member("b", "Bea", true)).unwrap_or_default();
    assert!(said.contains("could not be noted"), "{said}");
}
