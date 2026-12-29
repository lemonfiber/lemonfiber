use super::{marked, merged, stand, Stand};
use crate::accesses::{Access, Accesses, Answered, Chosen, OnRecord, Tried, Way};
use crate::instant::Instant;
use crate::invitation::{Offer, Offers};
use crate::ports::service::{ClaimMade, ClaimedAt, Claims, CodeUsed, Member, PasswordsChanged};

const fn at(seconds: u64) -> Instant {
    Instant::from_seconds(seconds)
}

/// Account 1, of which the media server `says` whether it has a password, or does not say.
fn account(says: Option<bool>) -> Member {
    Member {
        id: "1".to_owned(),
        name: "ana".to_owned(),
        claimed: says.unwrap_or(true),
        tells_password: says.is_some(),
        ..Member::default()
    }
}

fn holding(access: Access) -> OnRecord {
    OnRecord::Read(Accesses {
        claims_read: None,
        accounts: [("1".to_owned(), access)].into(),
    })
}

const fn chosen(seconds: u64, finished: bool) -> Chosen {
    Chosen {
        at: at(seconds),
        by: Way::Page,
        finished,
    }
}

const fn tried(seconds: u64, answered: Answered, left: Option<u64>) -> Tried {
    Tried {
        at: at(seconds),
        answered,
        because: None,
        signed_in_before: Some(at(10)),
        active_before: Some(at(20)),
        left: match left {
            Some(left) => Some(at(left)),
            None => None,
        },
    }
}

/// An offer made at 100 on account 1.
fn offered() -> Offers {
    let offer = Offer {
        offered: at(100),
        lapses: at(200),
        claim: None,
        sealed: None,
        code: false,
        unfinished: false,
    };
    [("1".to_owned(), offer)].into_iter().collect()
}

const NOTHING_SINCE: PasswordsChanged = PasswordsChanged {
    reaches_back: true,
    changed: Vec::new(),
};

/// A server that keeps a password on every account says nothing by it: an offer nobody took up
/// is still out, and what is not known is called neither.
#[test]
fn an_offer_stands_by_what_is_known_of_it_and_not_by_having_a_password() {
    for says in [None, Some(true), Some(false)] {
        let one = account(says);
        let stood = |access: Access, changed| stand(&one, &offered(), &holding(access), changed);
        let coded = Access {
            code_used: Some(at(150)),
            ..Access::default()
        };
        let coded_before = Access {
            code_used: Some(at(50)),
            ..Access::default()
        };
        let begun = Access {
            chosen: Some(chosen(150, false)),
            ..Access::default()
        };
        let known = Some(&NOTHING_SINCE);
        assert_eq!(stood(Access::default(), known), Stand::Out);
        assert_eq!(stood(coded_before, known), Stand::Out);
        assert_eq!(stood(coded.clone(), known), Stand::Code);
        assert_eq!(stood(Access::default(), None), Stand::Unsure);
        assert_eq!(stood(coded, None), Stand::Unsure);
        assert_eq!(stood(begun, known), Stand::Unsure);
    }
}

#[test]
fn an_offer_somebody_took_up_is_theirs_unless_the_password_came_off_again() {
    let took = chosen(150, true);
    let held = holding(Access {
        chosen: Some(took),
        ..Access::default()
    });
    for (says, stood) in [
        (None, Stand::Theirs(Some(took))),
        (Some(true), Stand::Theirs(Some(took))),
        (Some(false), Stand::Open),
    ] {
        assert_eq!(stand(&account(says), &offered(), &held, None), stood);
    }
}

/// An account nobody was offered is open where the server says so, or where the doctor found it
/// open and nobody gave it a password since.
#[test]
fn an_account_nobody_was_offered_is_open_only_on_word_that_it_is() {
    let nobody = Offers::default();
    let missing = OnRecord::Missing;
    let theirs = Stand::Theirs(None);
    assert_eq!(stand(&account(Some(true)), &nobody, &missing, None), theirs);
    assert_eq!(stand(&account(None), &nobody, &missing, None), theirs);
    assert_eq!(
        stand(&account(Some(false)), &nobody, &missing, None),
        Stand::Open
    );

    let opened = Access {
        tried: Some(tried(300, Answered::Opens, Some(301))),
        ..Access::default()
    };
    let found = stand(&account(None), &nobody, &holding(opened.clone()), None);
    assert_eq!(found, Stand::Open);
    let reset_since = Access {
        reset: Some(at(300)),
        ..opened.clone()
    };
    let found = stand(&account(None), &nobody, &holding(reset_since), None);
    assert_eq!(found, theirs);
    let chosen_since = Access {
        chosen: Some(chosen(400, true)),
        ..opened
    };
    let found = stand(&account(None), &nobody, &holding(chosen_since), None);
    assert_eq!(found, Stand::Theirs(Some(chosen(400, true))));
}

/// A password chosen before the last reset is not the one the account has now.
#[test]
fn a_password_from_before_a_reset_is_nobodys() {
    let held = holding(Access {
        chosen: Some(chosen(50, true)),
        reset: Some(at(60)),
        ..Access::default()
    });
    let stood = stand(&account(None), &Offers::default(), &held, None);
    assert_eq!(stood, Stand::Theirs(None));
}

/// How account 1 is last used, where the server names `seen` and `signed_in`, after `try_`.
fn used(seen: Option<u64>, signed_in: Option<u64>, try_: Tried) -> (Option<u64>, Option<u64>) {
    let member = Member {
        last_seen: seen.map(at),
        last_signed_in: signed_in.map(at),
        ..account(None)
    };
    let held = holding(Access {
        tried: Some(try_),
        ..Access::default()
    });
    let member = marked(member, &held);
    let seconds = |one: Option<Instant>| one.map(Instant::seconds);
    (seconds(member.last_seen), seconds(member.last_signed_in))
}

/// A try that opened an account is nobody's use of it, until the server names a later moment.
#[test]
fn a_try_of_the_doctors_is_nobodys_use_of_an_account() {
    let opened = || tried(300, Answered::Opens, Some(302));
    let before = (Some(20), Some(10));
    assert_eq!(used(Some(302), Some(301), opened()), before);
    assert_eq!(used(None, Some(302), opened()), before);
    assert_eq!(used(Some(302), None, opened()), before);
    assert_eq!(used(Some(303), None, opened()), (Some(303), None));
    let later = tried(400, Answered::Asks, Some(302));
    assert_eq!(
        used(Some(302), Some(301), later),
        before,
        "an earlier try's"
    );
    assert_eq!(used(Some(303), Some(301), opened()), (Some(303), Some(301)));
    assert_eq!(used(Some(302), Some(303), opened()), (Some(302), Some(303)));
}

/// Where the try's own mark was never read, and where it left none, the server's word stands.
#[test]
fn a_mark_that_may_be_somebodys_is_left_as_the_server_names_it() {
    for try_ in [
        tried(300, Answered::Opens, None),
        tried(300, Answered::Untried, None),
        tried(300, Answered::Asks, None),
    ] {
        assert_eq!(used(Some(302), Some(301), try_), (Some(302), Some(301)));
    }
}

fn claim(account: &str, seconds: u64, finished: bool) -> ClaimMade {
    ClaimMade {
        token: "t".to_owned(),
        account: account.to_owned(),
        name: format!("{account}-name"),
        at: seconds,
        by: ClaimedAt::Page,
        finished,
    }
}

/// The newest claim of an account is kept whichever order they come in, one finished before one
/// of the same moment that was not, and nothing the service forgot goes.
#[test]
fn the_newest_claim_and_the_last_use_of_a_code_are_kept() {
    let mut held = Accesses::default();
    let first = Claims {
        claims: vec![claim("1", 150, true), claim("1", 120, true)],
        codes: vec![
            CodeUsed {
                account: "2".to_owned(),
                at: 90,
            },
            CodeUsed {
                account: "2".to_owned(),
                at: 80,
            },
        ],
    };
    merged(&mut held, &first, at(500));
    let last = Claims {
        claims: vec![claim("1", 150, false), claim("3", 160, false)],
        codes: Vec::new(),
    };
    merged(&mut held, &last, at(600));
    let done = Claims {
        claims: vec![claim("3", 160, true)],
        codes: Vec::new(),
    };
    merged(&mut held, &done, at(700));

    assert_eq!(held.claims_read, Some(at(700)));
    let of = |id: &str| held.accounts.get(id).cloned().unwrap_or_default();
    assert_eq!(of("1").chosen, Some(chosen(150, true)));
    assert_eq!(of("1").name, "1-name");
    assert_eq!(of("2").code_used, Some(at(90)));
    assert_eq!(of("3").chosen, Some(chosen(160, true)));
}

/// An offer cut off before its account got its password is still out, whatever the server says
/// was changed.
#[test]
fn an_offer_cut_off_half_way_is_still_out() {
    let mut offers = offered();
    if let Some(offer) = offers.get_mut("1") {
        offer.unfinished = true;
    }
    let held = holding(Access {
        chosen: Some(chosen(150, true)),
        ..Access::default()
    });
    assert_eq!(stand(&account(None), &offers, &held, None), Stand::Out);
}
