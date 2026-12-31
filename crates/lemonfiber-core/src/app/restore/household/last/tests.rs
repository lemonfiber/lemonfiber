use std::sync::Arc;

use super::super::all_out;
use super::{kept, reading, standing};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::staying::alone::Kept;
use crate::app::staying::Out;
use crate::app::Ctx;
use crate::ports::service::Member;
use crate::test_support::media::member;

/// A run that keeps its archives in a layout of its own.
fn machine() -> Ctx {
    let ctx = crate::test_support::a_context().build();
    keeping_apart(ctx, &Arc::new(FakeArchive::roomy()))
}

/// `one` with their account switched off.
fn off(mut one: Member) -> Member {
    one.access.disabled = true;
    one
}

#[test]
fn a_name_stands_until_that_person_is_back() {
    let ctx = machine();
    let (bea, cas) = (member("b", "Bea", true), member("c", "Cas", true));
    let came = Kept {
        said: Vec::new(),
        out: vec![(bea, Out::Removed), (cas.clone(), Out::Gone)],
        joined: vec![member("d", "Dirk", true)],
        ..Kept::default()
    };
    assert_eq!(standing(&ctx, Some(&[])), None);
    kept(
        &ctx,
        (&came, crate::instant::Instant::from_seconds(5)),
        (all_out(&came, &[]), Vec::new()),
        None,
    );

    let named = |members: &[Member]| {
        let one = standing(&ctx, Some(members))?;
        let out: Vec<String> = one.kept_out.into_iter().map(|one| one.name).collect();
        Some((out, one.invite_again))
    };
    let some = |out: &[&str], again: &[&str]| {
        let own = |names: &[&str]| {
            names
                .iter()
                .map(|one| (*one).to_owned())
                .collect::<Vec<_>>()
        };
        Some((own(out), own(again)))
    };
    assert_eq!(named(&[off(cas.clone())]), some(&["Bea", "Cas"], &["Dirk"]));
    let dirk = member("new", "dirk", false);
    assert_eq!(named(&[cas.clone(), dirk.clone()]), some(&["Bea"], &[]));
    assert_eq!(named(&[cas, dirk, member("e", "Bea", false)]), None);

    let never = standing(&ctx, None).map(|one| (one.kept_out.len(), one.invite_again.len()));
    assert_eq!(
        never,
        Some((2, 1)),
        "all of it where nobody says who is in it"
    );

    let at = crate::instant::Instant::from_seconds(6);
    kept(
        &ctx,
        (&Kept::default(), at),
        (Vec::new(), Vec::new()),
        Some("nobody said".to_owned()),
    );
    let untold = standing(&ctx, Some(&[])).and_then(|one| one.untold);
    assert_eq!(untold.as_deref(), Some("nobody said"));
}

#[test]
fn a_run_that_keeps_no_archives_writes_down_no_name() {
    let ctx = crate::test_support::a_context().build();
    let at = crate::instant::Instant::from_seconds(5);
    kept(&ctx, (&Kept::default(), at), (Vec::new(), Vec::new()), None);
    assert_eq!(standing(&ctx, None), None);
    assert_eq!(reading(&ctx, None), None);
}
