use super::{Offer, Offered, Offers, Seen, Stage, closed, lapsed_unseen, offered, run_out};
use crate::accesses::judging::{Judged, Stand};
use crate::accesses::{Access as Kept, Accesses, Chosen, OnRecord, Way};
use crate::instant::Instant;
use crate::ports::service::{Access, Member};

/// The instant ISO-8601 text in UTC names, as the server writes one.
fn on(stamp: &str) -> Instant {
    Instant::from_service_text(stamp).unwrap_or(Instant::EPOCH)
}

fn member(id: &str, name: &str, claimed: bool) -> Member {
    Member {
        id: id.to_owned(),
        name: name.to_owned(),
        claimed,
        tells_password: true,
        last_signed_in: None,
        ..Member::default()
    }
}

fn offer(offered: &str) -> Offer {
    Offer {
        offered: on(offered),
        lapses: Instant::EPOCH,
        claim: None,
        sealed: None,
        code: false,
        stage: Stage::Ready,
        made: true,
    }
}

fn names(spent: &[Offered]) -> Vec<&str> {
    spent.iter().map(|o| o.member.name.as_str()).collect()
}

/// `each` account judged to stand as it says, with nothing on record.
fn judged(each: Vec<(Member, Stand)>) -> Judged {
    let stands = each.iter().map(|(one, stand)| (one.id.clone(), *stand));
    Judged {
        stands: stands.collect(),
        accounts: each.into_iter().map(|(one, _)| one).collect(),
        passwordless: std::collections::BTreeSet::new(),
        held: OnRecord::Missing,
        heard: true,
        outside: None,
    }
}

/// Every account of a household offered in August, but `9`, which nobody was.
fn everybody_offered(judged: &Judged) -> Offers {
    let ids = judged.accounts.iter().map(|one| one.id.clone());
    ids.filter(|id| id != "9")
        .map(|id| (id, offer("2026-08-01T09:00:00Z")))
        .collect()
}

/// Only an offer known not to be taken up runs out. One that was, one somebody got in to with a
/// code, one of which it is not known and an account nobody was offered are each left alone.
#[test]
fn only_an_offer_known_not_to_be_taken_up_runs_out() {
    let switched_off = Member {
        access: Access {
            disabled: true,
            ..Access::default()
        },
        ..member("5", "di", false)
    };
    let runs_the_server = Member {
        access: Access {
            administrator: true,
            ..Access::default()
        },
        ..member("6", "admin", false)
    };
    let household = judged(vec![
        (member("1", "ana", false), Stand::Out),
        (member("2", "bo", false), Stand::Theirs(None)),
        (member("3", "cy", false), Stand::Unsure),
        (member("4", "ed", false), Stand::Code),
        (switched_off, Stand::Out),
        (runs_the_server, Stand::Out),
        (member("9", "fay", false), Stand::Open),
    ]);

    let waiting = offered(&household, &everybody_offered(&household));
    let spent = run_out(&waiting, on("2026-08-27T09:00:00Z"));

    assert_eq!(names(&waiting), ["ana", "fay"]);
    let dated: Vec<_> = waiting.iter().map(|one| one.at).collect();
    assert_eq!(dated, [Some(on("2026-08-01T09:00:00Z")), None]);
    assert_eq!(names(&spent.withdrawn), ["ana"]);
    assert!(spent.suspended.is_empty());
}

/// Anything that says somebody was ever in an account keeps it, each on its own.
#[test]
fn an_account_anything_says_somebody_was_in_is_never_removed() {
    let then = Some(Instant::from_seconds(1_772_359_200));
    let seen = Member {
        last_seen: then,
        ..member("1", "ana", false)
    };
    let signed_in = Member {
        last_signed_in: then,
        ..member("2", "bo", false)
    };
    let accounts = vec![
        (seen, Stand::Out),
        (signed_in, Stand::Out),
        (member("3", "cy", false), Stand::Out),
        (member("4", "ed", false), Stand::Out),
        (member("5", "fay", false), Stand::Out),
    ];
    let mut household = judged(accounts);
    let chosen = Chosen {
        at: on("2026-01-04T09:00:00Z"),
        by: Way::Page,
        finished: false,
    };
    let claimed = Kept {
        chosen: Some(chosen),
        ..Kept::default()
    };
    let coded = Kept {
        code_used: then,
        ..Kept::default()
    };
    household.held = OnRecord::Read(Accesses {
        claims_read: None,
        accounts: [("3".to_owned(), claimed), ("4".to_owned(), coded)].into(),
    });

    let waiting = offered(&household, &everybody_offered(&household));
    let spent = run_out(&waiting, on("2026-08-27T09:00:00Z"));

    assert_eq!(names(&spent.suspended), ["ana", "bo", "cy", "ed"]);
    assert_eq!(names(&spent.withdrawn), ["fay"]);
}

/// An account nobody was ever in is removed only where this program made it, and is kept where
/// its offer does not say so; a share with an account held outside the stack goes either way.
#[test]
fn an_account_that_was_there_before_its_offer_is_kept() {
    let mut household = judged(vec![
        (member("1", "ana", false), Stand::Out),
        (member("2", "bo", false), Stand::Out),
    ]);
    let mut offers = everybody_offered(&household);
    if let Some(offer) = offers.get_mut("1") {
        offer.made = false;
    }
    let after = on("2026-08-27T09:00:00Z");

    let spent = run_out(&offered(&household, &offers), after);
    assert_eq!(names(&spent.suspended), ["ana"]);
    assert_eq!(names(&spent.withdrawn), ["bo"]);

    household.outside = Some("plex.tv".to_owned());
    let spent = run_out(&offered(&household, &offers), after);
    assert_eq!(names(&spent.withdrawn), ["ana", "bo"]);
    assert!(spent.suspended.is_empty());
}

#[test]
fn an_invitation_older_than_the_window_has_run_out() {
    let waiting = vec![
        Offered {
            member: member("1", "ana", false),
            at: Some(on("2026-08-01T09:00:00.0000000Z")),
            kept: false,
        },
        Offered {
            member: member("2", "bo", false),
            at: Some(on("2026-08-29T09:00:00.0000000Z")),
            kept: false,
        },
    ];

    let spent = run_out(&waiting, on("2026-08-27T09:00:00Z"));

    assert_eq!(
        names(&spent.withdrawn),
        ["ana"],
        "the wrong invitations were called finished"
    );
    assert_eq!(spent.every().count(), 1);
}

/// An offer made at `offered` that runs out at `lapses`.
fn lasting(offered: &str, lapses: &str) -> Offer {
    Offer {
        lapses: on(lapses),
        ..offer(offered)
    }
}

/// The names left on `offers` once what `household` closes is taken off, as `before` was on
/// record when it was read, on the thirtieth of August.
fn left(offers: &Offers, before: &Offers, household: &[Member]) -> Vec<String> {
    let mut held = offers.clone();
    let seen = Seen {
        household,
        offers: before,
    };
    closed(&mut held, &seen, on("2026-08-30T10:00:00Z"));
    held.keys().cloned().collect()
}

/// Offers of `each`, made and lapsing when it says.
fn offers(each: &[(&str, &str, &str)]) -> Offers {
    each.iter()
        .map(|(id, offered, lapses)| ((*id).to_owned(), lasting(offered, lapses)))
        .collect()
}

/// An offer is closed where its account is gone or was claimed in time. One claimed only
/// after it ran out stays, so nothing admits whoever claimed it.
#[test]
fn an_offer_taken_up_in_time_is_closed_and_one_still_out_is_not() {
    let household = [
        member("1", "ana", true),
        member("2", "bo", false),
        member("3", "cy", true),
    ];
    let offers = offers(&[
        ("1", "2026-08-29T10:00:00Z", "2026-08-31T10:00:00Z"),
        ("2", "2026-08-29T10:00:00Z", "2026-08-31T10:00:00Z"),
        ("3", "2026-08-01T10:00:00Z", "2026-08-03T10:00:00Z"),
        ("9", "2026-08-29T10:00:00Z", "2026-08-31T10:00:00Z"),
    ]);

    assert_eq!(
        left(&offers, &offers, &household),
        ["2", "3"],
        "the record did not keep exactly the unclaimed offer and the one claimed late"
    );
}

/// An offer recorded or changed since the household was read is not one that reading can
/// close, whether its account was not there yet or was still claimed then.
#[test]
fn an_offer_recorded_since_the_household_was_read_stays() {
    let household = [member("1", "ana", true)];
    let before = offers(&[("1", "2026-08-28T10:00:00Z", "2026-08-30T09:00:00Z")]);
    let since = offers(&[
        ("1", "2026-08-29T10:00:00Z", "2026-08-31T10:00:00Z"),
        ("4", "2026-08-29T10:00:00Z", "2026-08-31T10:00:00Z"),
    ]);

    assert_eq!(left(&since, &before, &household), ["1", "4"]);
    assert!(left(&since, &since, &household).is_empty());
}

/// An offer recorded a moment before the household was read stays: a reset is written down
/// before its password comes off, so its account still reads as claimed.
#[test]
fn an_offer_recorded_a_moment_ago_stays() {
    let household = [member("1", "ana", true), member("2", "bo", true)];
    let offers = offers(&[
        ("1", "2026-08-30T09:59:58Z", "2026-09-01T09:59:58Z"),
        ("2", "2026-08-30T09:00:00Z", "2026-09-01T09:00:00Z"),
    ]);

    assert_eq!(left(&offers, &offers, &household), ["1"]);
}

#[test]
fn an_offer_still_out_past_its_end_is_one_nobody_was_seen_to_take_up() {
    let offers: Offers = [
        (
            "1".to_owned(),
            lasting("2026-08-01T10:00:00Z", "2026-08-03T10:00:00Z"),
        ),
        (
            "2".to_owned(),
            lasting("2026-08-29T10:00:00Z", "2026-08-31T10:00:00Z"),
        ),
        ("3".to_owned(), offer("2026-08-29T10:00:00Z")),
    ]
    .into_iter()
    .collect();
    let now = on("2026-08-30T10:00:00Z");

    assert!(lapsed_unseen(&offers, "1", now), "a lapsed offer");
    assert!(!lapsed_unseen(&offers, "2", now), "an offer still standing");
    assert!(
        lapsed_unseen(&offers, "3", now),
        "an offer whose end is the epoch"
    );
    assert!(
        !lapsed_unseen(&offers, "4", now),
        "an account never offered"
    );
}

/// An account by the name of one that was being made when a run was cut off is no offer, whatever
/// case its name is in: nothing of it runs out, however long ago that was.
#[test]
fn an_account_by_the_name_of_one_being_made_is_no_offer() {
    let mut offers = Offers::default();
    let began = on("2026-08-01T09:00:00Z");
    offers.making.insert("ana".to_owned(), began);

    assert!(offers.cut_off(&member("1", "Ana", false)));
    assert!(!offers.cut_off(&member("2", "bo", false)));
    assert!(offers.is_empty());

    let mut used = member("1", "Ana", false);
    used.last_seen = Some(began);
    assert!(!offers.cut_off(&used));
    offers.insert("1".to_owned(), Offer::begun(began));
    assert!(!offers.cut_off(&member("1", "Ana", false)));
}

/// The note that an account was being made is kept while the media server may still make it, and
/// while it holds one by that name nobody has been in.
#[test]
fn what_was_being_made_is_forgotten_once_nothing_is_left_to_tell() {
    let began = on("2026-08-01T09:00:00Z");
    let mut used = member("3", "cy", true);
    used.last_signed_in = Some(began);
    let household = [member("1", "Ana", false), used];
    let kept = |seconds: u64| {
        let mut offers = Offers::default();
        for name in ["ana", "bo", "cy"] {
            offers.making.insert(name.to_owned(), began);
        }
        let seen = offers.clone();
        let seen = Seen {
            household: &household,
            offers: &seen,
        };
        closed(&mut offers, &seen, began.later(seconds));
        offers.making.into_keys().collect::<Vec<_>>()
    };

    assert_eq!(kept(60), ["ana", "bo", "cy"]);
    assert_eq!(kept(3600), ["ana"]);
}

/// An offer of 0.19.2 whose account is gone stays until it runs out, so its person is told of;
/// one of this build goes.
#[test]
fn an_open_offer_whose_account_is_gone_stays_until_it_runs_out() {
    let mut offers = offers(&[
        ("1", "2026-08-29T09:00:00Z", "2026-08-31T09:00:00Z"),
        ("2", "2026-08-28T09:00:00Z", "2026-08-30T09:00:00Z"),
        ("3", "2026-08-29T09:00:00Z", "2026-08-31T09:00:00Z"),
    ]);
    for id in ["1", "2"] {
        if let Some(offer) = offers.get_mut(id) {
            offer.stage = Stage::Open;
        }
    }

    assert_eq!(left(&offers, &offers, &[]), ["1"]);
}

/// A record in another format is refused, never read as one that holds nothing.
#[test]
fn a_record_in_another_format_is_refused() {
    for record in [
        r#"{"format":1,"offers":{}}"#,
        r#"{"format":2,"offers":{},"more":true}"#,
    ] {
        assert!(serde_json::from_str::<Offers>(record).is_err(), "{record}");
    }
    assert!(
        serde_json::from_str::<Offers>(r#"{"format":2,"offers":{}}"#)
            .is_ok_and(|offers| offers.is_empty())
    );
}
