use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::{Stand, UNDER_WAY, changes, claims_read, marked, merged, paid, stand};
use crate::accesses::{Access, Accesses, Answered, Chosen, OnRecord, Tried, Way, noted, on_record};
use crate::instant::Instant;
use crate::invitation::{Offer, Offers, Stage};
use crate::ports::service::{ClaimMade, ClaimedAt, Claims, CodeUsed, Member, PasswordsChanged};
use crate::test_support::{a_context, media};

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
        stage: Stage::Ready,
        made: true,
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
        let stood =
            |access: Access, changed| stand(&one, &offered(), &holding(access), changed, at(900));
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
        assert_eq!(
            stand(&account(says), &offered(), &held, None, at(900)),
            stood
        );
    }
}

/// An account 0.19.2 offered without a password is its person's once it has one while the offer
/// stands, though nothing says when they chose it, late where that is seen only after, and out
/// while it has none.
#[test]
fn an_account_offered_open_is_theirs_once_it_has_a_password() {
    let mut offers = offered();
    if let Some(offer) = offers.get_mut("1") {
        offer.stage = Stage::Open;
    }
    let held = holding(Access::default());
    for (says, now, stood) in [
        (true, 150, Stand::Theirs(None)),
        (true, 900, Stand::Late),
        (false, 150, Stand::Out),
        (false, 900, Stand::Out),
    ] {
        let one = account(Some(says));
        assert_eq!(stand(&one, &offers, &held, None, at(now)), stood);
    }
}

/// An account nobody was offered is open where the server says so, or where the doctor found it
/// open and nobody gave it a password since.
#[test]
fn an_account_nobody_was_offered_is_open_only_on_word_that_it_is() {
    let nobody = Offers::default();
    let missing = OnRecord::Missing;
    let theirs = Stand::Theirs(None);
    assert_eq!(
        stand(&account(Some(true)), &nobody, &missing, None, at(900)),
        theirs
    );
    assert_eq!(
        stand(&account(None), &nobody, &missing, None, at(900)),
        theirs
    );
    assert_eq!(
        stand(&account(Some(false)), &nobody, &missing, None, at(900)),
        Stand::Open
    );

    let opened = Access {
        tried: Some(tried(300, Answered::Opens, Some(301))),
        ..Access::default()
    };
    let found = stand(
        &account(None),
        &nobody,
        &holding(opened.clone()),
        None,
        at(900),
    );
    assert_eq!(found, Stand::Open);
    let reset_since = Access {
        reset: Some(at(300)),
        ..opened.clone()
    };
    let found = stand(
        &account(None),
        &nobody,
        &holding(reset_since),
        None,
        at(900),
    );
    assert_eq!(found, theirs);
    let chosen_since = Access {
        chosen: Some(chosen(400, true)),
        ..opened
    };
    let found = stand(
        &account(None),
        &nobody,
        &holding(chosen_since),
        None,
        at(900),
    );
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
    let stood = stand(&account(None), &Offers::default(), &held, None, at(900));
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
        offer.stage = Stage::Unfinished;
    }
    let held = holding(Access {
        chosen: Some(chosen(150, true)),
        ..Access::default()
    });
    assert_eq!(
        stand(&account(None), &offers, &held, None, at(900)),
        Stand::Out
    );
}

/// A machine with a media server and a service that answers invitations, answering `routes`.
fn machine(tag: &str, routes: Vec<(&'static str, Answer)>) -> (crate::app::Ctx, Arc<Fake>) {
    let scratch = Scratch::named(&format!("judging-{tag}"));
    let _ = std::fs::create_dir_all(&scratch);
    let (env, stack) = (scratch.join(".env"), scratch.join("stack"));
    let http = Fake::by_path(routes);
    let ctx = a_context()
        .holding(scratch)
        .settings(crate::config::Settings {
            env_file: Some(env),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .build()
        .with_http(http.clone());
    (media::inviting(ctx), http)
}

/// Claims that could not be read are said to be, so nobody is judged as though there were none.
#[tokio::test]
async fn claims_that_cannot_be_read_are_said_to_be() {
    let refusing = vec![(media::declining("claims"), media::refusing())];
    let (ctx, http) = machine("unclaimed", refusing);

    let (_, read) = claims_read(&ctx).await;

    assert!(!read);
    assert!(http.asked_for(media::declining("claims")));
}

/// A record of changed passwords that starts after the first offer is asked again from each
/// later one.
#[tokio::test]
async fn changes_are_asked_from_each_offer_the_record_does_not_reach_back_to() {
    let short = PasswordsChanged {
        reaches_back: false,
        changed: Vec::new(),
    };
    let answers = vec![(
        media::identity("passwords_changed"),
        media::answered(&short),
    )];
    let (ctx, http) = machine("unreached", answers);
    let Some(server) = crate::app::members::household(&ctx).await else {
        unreachable!("the machine has a media server to ask")
    };
    let mut offers = offered();
    let mut later = offers.get("1").cloned().unwrap_or_else(|| unreachable!());
    later.offered = at(150);
    offers.insert("2".to_owned(), later);
    let mut second = account(None);
    second.id = "2".to_owned();

    let found = changes(server.as_ref(), &[account(None), second], &offers).await;

    assert_eq!(found.len(), 2);
    let asked = media::asked(&http.requests(), "passwords_changed");
    assert_eq!(asked.len(), 2, "{asked:?}");
}

/// A right an account is owed and has is let go of once no reset can be under way, and never by a
/// rehearsal; one it is without stays owed.
#[tokio::test]
async fn a_right_is_owed_no_more_once_the_media_server_says_they_have_it() {
    for (tag, administers, ago, rehearsing, stays) in [
        ("has-it", true, UNDER_WAY, false, false),
        ("under-way", true, UNDER_WAY - 1, false, true),
        ("without", false, UNDER_WAY, false, true),
        ("rehearsed", true, UNDER_WAY, true, true),
    ] {
        let (mut ctx, _) = machine(tag, Vec::new());
        let mut one = account(None);
        one.access.administrator = administers;
        let since = ctx.stamp().earlier(ago);
        assert!(noted(&ctx, &one, &mut |access| access.owed = Some(since)).is_ok());
        ctx.dry_run = rehearsing;

        paid(&ctx, std::slice::from_ref(&one), &on_record(&ctx));

        let owed = on_record(&ctx).of("1").and_then(|access| access.owed);
        assert_eq!(owed.is_some(), stays, "{tag}");
    }
}

/// Claims are read beside a record that cannot be read, which stays as it was.
#[tokio::test]
async fn a_record_that_cannot_be_read_takes_no_claims() {
    let claims = Claims {
        claims: vec![claim("1", 150, true)],
        codes: Vec::new(),
    };
    let answering = vec![(media::declining("claims"), media::answered(&claims))];
    let (ctx, _) = machine("damaged", answering);
    let record = crate::app::targets::beside_env(&ctx, crate::config::paths::ACCESSES);
    assert!(
        record
            .as_ref()
            .is_some_and(|at| std::fs::write(at, "not a record").is_ok())
    );

    let (held, read) = claims_read(&ctx).await;

    assert!(matches!(held, OnRecord::Unreadable(_)) && !read);
    let kept = record.and_then(|at| std::fs::read_to_string(at).ok());
    assert_eq!(kept.as_deref(), Some("not a record"));
}

/// Where the media server does not say whose password was changed, that is known of nobody.
#[tokio::test]
async fn a_server_that_does_not_say_leaves_every_change_unknown() {
    let refusing = vec![(media::identity("passwords_changed"), media::refusing())];
    let (ctx, _) = machine("unsaid", refusing);
    let Some(server) = crate::app::members::household(&ctx).await else {
        unreachable!("the machine has a media server to ask")
    };

    let found = changes(server.as_ref(), &[account(None)], &offered()).await;

    assert!(found.is_empty(), "{found:?}");
}
