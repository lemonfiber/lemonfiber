use super::{Access, Chosen, TakenUp, Way, taken_up};
use crate::instant::Instant;
use crate::invitation::{Offer, Stage};
use crate::ports::service::{Member, PasswordChanged, PasswordsChanged};

/// When the offer was made, and when it runs out.
const OFFERED: u64 = 1_785_574_800;
const LAPSES: u64 = OFFERED + 48 * 3_600;

const fn at(seconds: u64) -> Instant {
    Instant::from_seconds(seconds)
}

/// The media server's record of ana's password changed at each of `moments`, and of somebody
/// else's.
fn changed(reaches_back: bool, moments: &[Option<u64>]) -> PasswordsChanged {
    let hers = moments.iter().map(|moment| PasswordChanged {
        member: "1".to_owned(),
        at: moment.map(at),
    });
    let others = PasswordChanged {
        member: "2".to_owned(),
        at: Some(at(OFFERED + 9_000)),
    };
    PasswordsChanged {
        reaches_back,
        changed: hers.chain([others]).collect(),
    }
}

/// What is told at `now` of an offer on ana's account, of which the media server `tells` whether
/// it has a password, with `chosen` on record and `changed` in the server's log.
fn told(
    tells: Option<bool>,
    chosen: Option<Chosen>,
    changed: Option<&PasswordsChanged>,
    now: u64,
) -> TakenUp {
    let offer = Offer {
        stage: Stage::Open,
        ..Offer::begun(at(OFFERED))
    };
    let member = Member {
        id: "1".to_owned(),
        tells_password: tells.is_some(),
        claimed: tells.unwrap_or(true),
        ..Member::default()
    };
    let recorded = Access {
        chosen,
        ..Access::default()
    };
    taken_up(&member, &offer, Some(&recorded), changed, at(now))
}

const fn choosing(seconds: u64, by: Way, finished: bool) -> Chosen {
    Chosen {
        at: at(seconds),
        by,
        finished,
    }
}

/// An account that has a password now, though nothing says since when, is its person's while the
/// offer stands and nobody's that can be vouched for once it ran out. One that has none is still
/// offered, either way.
#[test]
fn a_password_nothing_dates_is_taken_on_trust_only_until_the_offer_runs_out() {
    for silent in [
        None,
        Some(changed(false, &[])),
        Some(changed(true, &[])),
        Some(changed(true, &[None])),
        Some(changed(true, &[Some(OFFERED + 2)])),
    ] {
        let silent = silent.as_ref();
        assert_eq!(told(Some(true), None, silent, LAPSES - 1), TakenUp::Undated);
        assert_eq!(told(Some(true), None, silent, LAPSES), TakenUp::Late);
        for now in [LAPSES - 1, LAPSES] {
            assert_eq!(told(Some(false), None, silent, now), TakenUp::No);
        }
    }
}

/// One chosen in time is its person's whenever it is looked at, also where it was changed again
/// or taken off since.
#[test]
fn a_password_chosen_in_time_is_its_persons_whenever_that_is_seen() {
    let soon = OFFERED + 9_000;
    let again = changed(false, &[Some(OFFERED + 2), Some(soon), Some(LAPSES + 9)]);
    let chosen = TakenUp::Yes(choosing(soon, Way::MediaServer, true));
    for tells in [Some(true), Some(false), None] {
        assert_eq!(told(tells, None, Some(&again), LAPSES + 10), chosen);
    }

    let page = choosing(soon, Way::Page, true);
    let now = LAPSES + 10;
    assert_eq!(told(None, Some(page), None, now), TakenUp::Yes(page));
    let begun = choosing(soon, Way::Page, false);
    assert_eq!(told(None, Some(begun), None, now), TakenUp::NotKnown);
}

/// One chosen only after the offer ran out is nobody's that can be vouched for.
#[test]
fn a_password_chosen_after_the_offer_ran_out_is_late() {
    let late = changed(true, &[Some(LAPSES)]);
    for tells in [Some(true), None] {
        assert_eq!(told(tells, None, Some(&late), LAPSES + 10), TakenUp::Late);
    }
}

/// Where the media server does not tell of passwords, only its record of changes does, and the
/// change that emptied the account leaves it untold.
#[test]
fn where_the_server_does_not_tell_its_record_of_changes_does() {
    let nothing = changed(true, &[]);
    assert_eq!(told(None, None, Some(&nothing), LAPSES), TakenUp::No);
    for unsure in [
        None,
        Some(changed(false, &[])),
        Some(changed(true, &[None])),
        Some(changed(true, &[Some(OFFERED + 2)])),
    ] {
        let told = told(None, None, unsure.as_ref(), LAPSES);
        assert_eq!(told, TakenUp::NotKnown, "{unsure:?}");
    }
}
