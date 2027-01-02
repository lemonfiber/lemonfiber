use std::collections::BTreeSet;

use super::entry;
use crate::accesses::judging::{Judged, Stand};
use crate::accesses::{Access, Accesses, Answered, Chosen, OnRecord, Tried, Way};
use crate::instant::Instant;
use crate::invitation::{Offer, Stage};
use crate::model::{ChosenAt, MemberEntry, WayIn};
use crate::ports::service::Member;

const DAY: u64 = 86_400;

const fn day(days: u64) -> Instant {
    Instant::from_seconds(1_767_225_600 + days * DAY)
}

/// Ana, of whom the media server `tells` whether she has a password.
fn ana(tells: bool) -> Member {
    Member {
        id: "1".to_owned(),
        name: "ana".to_owned(),
        tells_password: tells,
        ..Member::default()
    }
}

/// A household in which ana stands as `stand`, with `access` on record.
fn judged(stand: Stand, access: Access) -> Judged {
    Judged {
        accounts: Vec::new(),
        stands: [("1".to_owned(), stand)].into(),
        passwordless: BTreeSet::new(),
        held: OnRecord::Read(Accesses {
            claims_read: None,
            accounts: [("1".to_owned(), access)].into(),
        }),
        heard: true,
        outside: None,
    }
}

/// How ana, who stands as `stand` with `access` on record, is said to get in on the fifth day,
/// where the media server `tells` of passwords, on an offer from the first to `until`.
fn told(stand: Stand, access: Access, tells: bool, until: Option<u64>) -> MemberEntry {
    let offer = until.map(|until| Offer {
        offered: day(1),
        lapses: day(until),
        claim: None,
        sealed: None,
        code: false,
        stage: Stage::Ready,
        made: true,
    });
    entry(&ana(tells), &judged(stand, access), offer.as_ref(), day(5))
}

/// The way in and what is said of it, which holds no moment whichever it is.
fn said(entry: &MemberEntry) -> (Option<WayIn>, &str) {
    let said = entry.way_said.as_deref().unwrap_or_default();
    assert!(!said.contains("UTC") && !said.contains("2026"), "{said}");
    (entry.way_in, said)
}

const fn tried(answered: Answered) -> Access {
    Access {
        name: String::new(),
        chosen: None,
        code_used: None,
        reset: None,
        tried: Some(Tried {
            at: day(4),
            answered,
            because: None,
            signed_in_before: None,
            active_before: None,
            left: None,
        }),
        owed: None,
        ended: None,
    }
}

#[test]
fn a_password_of_their_own_is_said_with_when_and_where_it_was_chosen() {
    for (by, at, words) in [
        (
            Way::Page,
            ChosenAt::Page,
            "on the page of their personal link",
        ),
        (Way::App, ChosenAt::App, "in the app"),
        (
            Way::MediaServer,
            ChosenAt::MediaServer,
            "at the media server",
        ),
    ] {
        let chosen = Chosen {
            at: day(2),
            by,
            finished: true,
        };
        let entry = told(
            Stand::Theirs(Some(chosen)),
            Access::default(),
            false,
            Some(3),
        );
        let (way, line) = said(&entry);
        assert_eq!(way, Some(WayIn::Password));
        assert!(line.contains(words), "{line}");
        assert_eq!(entry.chosen.map(|one| (one.at, one.by)), Some((day(2), at)));
        assert_eq!(
            entry.link_until, None,
            "a link somebody used is no longer good"
        );
    }
}

#[test]
fn an_open_invitation_says_until_when_its_link_is_good_or_that_it_ran_out() {
    let open = told(Stand::Out, Access::default(), false, Some(6));
    assert_eq!(open.way_in, Some(WayIn::Invited));
    assert_eq!(
        (open.invited_at, open.link_until),
        (Some(day(1)), Some(day(6)))
    );
    assert!(said(&open).1.contains("the link is good still"));

    let over = told(Stand::Out, Access::default(), false, Some(3));
    assert!(said(&over).1.contains("the link ran out"));
    assert_eq!(over.link_until, Some(day(3)));
}

/// An invitation that was cut off handed nobody a link, so none is said to be good.
#[test]
fn an_invitation_that_was_cut_off_is_said_to_have_no_link() {
    let judged = judged(Stand::Out, Access::default());
    let begun = Offer::begun(day(4));

    let cut_off = entry(&ana(true), &judged, Some(&begun), day(5));

    let (way, line) = said(&cut_off);
    assert_eq!(way, Some(WayIn::Invited));
    assert!(line.contains("lemonfiber reissue ana gives one"), "{line}");
    assert!(!line.contains("good still"), "{line}");
    assert_eq!(
        (cut_off.invited_at, cut_off.link_until),
        (Some(day(4)), None)
    );
}

/// An account first seen with a password once its invitation had run out is not vouched for, and
/// what gives its person a way in is said.
#[test]
fn an_account_taken_up_too_late_is_not_vouched_for() {
    let late = told(Stand::Late, Access::default(), true, Some(3));

    let (way, line) = said(&late);
    assert_eq!(way, Some(WayIn::NotKnown));
    assert!(line.contains("lemonfiber does not let them in"), "{line}");
    assert!(line.contains("lemonfiber reissue ana"), "{line}");
}

/// An account 0.19.2 offered is said to be open to anybody, whether or not the media server tells of
/// passwords, and no link of it is said to be good.
#[test]
fn an_account_offered_open_is_said_to_be_open() {
    let offer = Offer {
        stage: Stage::Open,
        ..Offer::begun(day(4))
    };
    for tells in [true, false] {
        let mut judged = judged(Stand::Out, Access::default());
        if tells {
            judged.passwordless.insert("1".to_owned());
        }

        let open = entry(&ana(tells), &judged, Some(&offer), day(5));

        let (way, line) = said(&open);
        assert_eq!(way, Some(WayIn::Open));
        assert!(line.contains("invited by an earlier version"), "{line}");
        assert_eq!((open.invited_at, open.link_until), (Some(day(4)), None));
    }
}

/// An account no offer is on record of is said to be invited and nothing of a link.
#[test]
fn an_invitation_with_no_offer_on_record_says_nothing_of_a_link() {
    let entry = told(Stand::Out, Access::default(), true, None);
    let (way, line) = said(&entry);
    assert_eq!(way, Some(WayIn::Invited));
    assert!(!line.contains("link"), "{line}");
}

#[test]
fn a_code_and_no_password_says_when_and_how_they_get_a_password() {
    let used = Access {
        code_used: Some(day(2)),
        ..Access::default()
    };
    let good = told(Stand::Code, used.clone(), false, Some(6));
    let (way, line) = said(&good);
    assert_eq!((way, good.code_used), (Some(WayIn::Code), Some(day(2))));
    assert!(line.contains("is good still"), "{line}");
    assert_eq!(good.link_until, Some(day(6)));

    for entry in [
        told(Stand::Code, used.clone(), false, Some(3)),
        told(Stand::Theirs(None), used, true, None),
    ] {
        let (way, line) = said(&entry);
        assert_eq!(way, Some(WayIn::Code));
        assert!(
            line.contains("lemonfiber reissue ana gives a new one"),
            "{line}"
        );
    }
}

#[test]
fn an_account_open_to_anybody_is_said_to_be_with_when_it_was_found() {
    let entry = told(Stand::Open, tried(Answered::Opens), false, None);
    let (way, line) = said(&entry);
    assert_eq!(way, Some(WayIn::Open));
    assert!(
        line.contains("anybody who knows the name gets in"),
        "{line}"
    );
    assert!(line.contains("as the doctor found"), "{line}");
    assert_eq!(entry.tried_at, Some(day(4)));
}

/// What nothing tells is said as that, and never as a password.
#[test]
fn what_nothing_tells_is_not_known_and_never_shown_as_safe() {
    let begun = Chosen {
        at: day(2),
        by: Way::Page,
        finished: false,
    };
    let reset = Access {
        reset: Some(day(2)),
        ..Access::default()
    };
    for entry in [
        told(Stand::Unsure, Access::default(), true, Some(6)),
        told(Stand::Theirs(Some(begun)), Access::default(), true, None),
        told(Stand::Theirs(None), Access::default(), false, None),
        told(Stand::Theirs(None), tried(Answered::Untried), false, None),
        told(Stand::Theirs(None), reset, true, None),
    ] {
        let (way, line) = said(&entry);
        assert_eq!(way, Some(WayIn::NotKnown), "{line}");
        assert!(line.contains("not known"), "{line}");
        assert_eq!(entry.chosen, None);
    }
}

#[test]
fn a_password_is_taken_on_the_servers_word_or_on_a_try_that_was_refused() {
    let asks = told(Stand::Theirs(None), tried(Answered::Asks), false, None);
    let tells = told(Stand::Theirs(None), Access::default(), true, None);
    assert_eq!((asks.tried_at, tells.tried_at), (Some(day(4)), None));
    for entry in [asks, tells] {
        assert_eq!(said(&entry).0, Some(WayIn::Password));
        assert_eq!(entry.chosen, None);
    }
}

/// An account a service outside the stack holds is said to be that service's, with whether its
/// person accepted, and nothing of a way in.
#[test]
fn an_account_held_elsewhere_is_said_with_whether_it_was_accepted() {
    for (stand, accepted) in [(Stand::Theirs(None), true), (Stand::Pending, false)] {
        let mut judged = judged(stand, Access::default());
        judged.outside = Some("accounts.example".to_owned());

        let entry = entry(&ana(false), &judged, None, day(5));

        assert_eq!(entry.own_account.as_deref(), Some("accounts.example"));
        assert_eq!((entry.accepted, entry.way_in), (Some(accepted), None));
    }
}

/// A one-time code used since a reset, and since the password chosen before it, is how they got
/// in last.
#[test]
fn a_code_used_since_the_password_before_it_is_how_they_got_in() {
    let access = Access {
        chosen: Some(Chosen {
            at: day(1),
            by: Way::Page,
            finished: true,
        }),
        reset: Some(day(2)),
        code_used: Some(day(3)),
        ..Access::default()
    };
    let entry = told(Stand::Theirs(None), access, true, None);
    assert_eq!(entry.way_in, Some(WayIn::Code));
}

/// Why a try told nothing is said with it.
#[test]
fn why_a_try_told_nothing_is_said() {
    let mut access = tried(Answered::Untried);
    if let Some(tried) = &mut access.tried {
        tried.because = Some("it is locked".to_owned());
    }
    let entry = told(Stand::Theirs(None), access, false, None);
    let (way, line) = said(&entry);
    assert_eq!(way, Some(WayIn::NotKnown));
    assert!(
        line.contains("the doctor could not tell, since it is locked"),
        "{line}"
    );
}
