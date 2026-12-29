use super::{closed, lapsed_unseen, offered, run_out, Offer, Offered, Offers, Seen};
use crate::instant::Instant;
use crate::ports::service::{Access, Invited, Member};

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

fn invited(id: &str, at: Option<Instant>) -> Invited {
    Invited {
        member: id.to_owned(),
        at,
    }
}

fn offer(offered: &str) -> Offer {
    Offer {
        offered: on(offered),
        lapses: Instant::EPOCH,
        decline: None,
        claim: None,
        unfinished: false,
    }
}

fn names(spent: &[Offered]) -> Vec<&str> {
    spent.iter().map(|o| o.member.name.as_str()).collect()
}

#[test]
fn only_the_accounts_somebody_could_still_claim_are_judged() {
    let switched_off = Member {
        access: Access {
            disabled: true,
            ..Access::default()
        },
        ..member("4", "di", false)
    };
    let runs_the_server = Member {
        access: Access {
            administrator: true,
            ..Access::default()
        },
        ..member("5", "admin", false)
    };
    let household = vec![
        member("1", "ana", false),
        member("2", "bo", true),
        member("3", "cy", false),
        switched_off,
        runs_the_server,
    ];
    let offers: Offers = [("1".to_owned(), offer("2026-08-29T09:00:00Z"))]
        .into_iter()
        .collect();

    let waiting = offered(household, &[], &offers);

    assert_eq!(
        names(&waiting),
        ["ana", "cy"],
        "an account nobody can claim was read as an invitation"
    );
    assert_eq!(
        waiting.iter().map(|one| one.at).collect::<Vec<_>>(),
        [Some(on("2026-08-29T09:00:00Z")), None],
        "an account this program never offered was given a date"
    );
}

/// An account this program never offered does not run out, however old it is, whether
/// anybody has signed in to it, and whatever the media server remembers of it.
#[test]
fn an_account_this_program_never_offered_does_not_run_out() {
    let signed_in = Member {
        last_seen: Some(Instant::from_seconds(1_772_359_200)),
        ..member("3", "cy", false)
    };
    let household = vec![
        member("1", "ana", false),
        member("2", "bo", false),
        signed_in,
    ];
    let records = [
        invited("1", Some(on("2026-01-04T09:00:00Z"))),
        invited("2", None),
        invited("3", Some(on("2026-01-04T09:00:00Z"))),
    ];

    let waiting = offered(household, &records, &Offers::new());
    let spent = run_out(&waiting, on("2026-08-27T09:00:00Z"));

    assert_eq!(names(&waiting), ["ana", "bo", "cy"]);
    assert_eq!(spent.every().count(), 0, "{spent:?}");
}

#[test]
fn an_invitation_older_than_the_window_has_run_out() {
    let waiting = vec![
        Offered {
            member: member("1", "ana", false),
            at: Some(on("2026-08-01T09:00:00.0000000Z")),
        },
        Offered {
            member: member("2", "bo", false),
            at: Some(on("2026-08-29T09:00:00.0000000Z")),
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

/// An account somebody has been in is switched off when its window closes, not removed.
///
/// A reset returns a member's account to having no password; removing it when nobody
/// claims it again in time would take what they watched with it.
#[test]
fn a_reset_that_runs_out_is_switched_off_rather_than_removed() {
    let been_in = Member {
        last_seen: Some(Instant::from_seconds(1_772_359_200)),
        ..member("1", "ana", false)
    };
    let waiting = vec![
        Offered {
            member: been_in,
            at: Some(on("2026-08-01T09:00:00Z")),
        },
        Offered {
            member: member("2", "bo", false),
            at: Some(on("2026-08-01T09:00:00Z")),
        },
    ];

    let spent = run_out(&waiting, on("2026-08-27T09:00:00Z"));

    assert_eq!(names(&spent.suspended), ["ana"]);
    assert_eq!(names(&spent.withdrawn), ["bo"]);
    assert_eq!(
        spent
            .every()
            .map(|o| o.member.name.as_str())
            .collect::<Vec<_>>(),
        ["bo", "ana"]
    );
}

/// An account whose password moved after it was offered is somebody's now: a member who
/// claimed it and took the password off again is not an invitation that ran out.
#[test]
fn an_account_whose_password_moved_since_the_offer_does_not_run_out() {
    let household = vec![
        member("1", "ana", false),
        member("2", "bo", false),
        member("3", "cy", false),
    ];
    let offers: Offers = ["1", "2", "3"]
        .into_iter()
        .map(|id| (id.to_owned(), offer("2026-08-01T09:00:00Z")))
        .collect();
    let records = [
        invited("1", Some(on("2026-08-01T21:00:00Z"))),
        invited("2", Some(on("2026-08-01T09:00:02Z"))),
        invited("3", Some(on("2026-01-04T09:00:00Z"))),
    ];

    let waiting = offered(household, &records, &offers);
    let spent = run_out(&waiting, on("2026-08-27T09:00:00Z"));

    assert_eq!(
        waiting
            .iter()
            .map(|one| one.at.is_some())
            .collect::<Vec<_>>(),
        [false, true, true],
        "only a password moved well after the offer ends it"
    );
    assert_eq!(names(&spent.withdrawn), ["bo", "cy"]);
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
    held.into_keys().collect()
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
