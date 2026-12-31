//! What keeps an account from being offered with a personal link, each with nothing left behind
//! that somebody could get in with and a refusal that says what to do.

use lemonfiber_core::app::{Allowance, Command, Inviting, Outcome};
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::{Invitation, WayIn};
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_core::ports::service::{
    HoldAside, LockStanding, LockedOut, LockedOuts, Member, Reaching,
};
use lemonfiber_fixtures::http::Answer;
use lemonfiber_fixtures::ports::{moment, HOUR};
use lemonfiber_testing::guards::DECLINE;
use lemonfiber_testing::media;
use lemonfiber_testing::requests::REQUESTS;

use crate::common::losing::{changing, Home};

/// The code `refused` was refused with.
fn code(refused: Result<Invitation, Box<Problem>>) -> String {
    let problem = refused.err();
    problem.map_or_else(String::new, |problem| problem.code.as_str().to_owned())
}

/// How often the media server was asked `operation` in `home`.
fn times(home: &Home, operation: &str) -> usize {
    media::asked(&home.http.requests(), operation).len()
}

/// A plugin whose contract is from before personal links makes and resets nothing, and is the
/// one the command that updates it names.
#[tokio::test]
async fn a_plugin_from_before_personal_links_makes_and_resets_nothing() {
    for (tag, plugin, spoken) in [
        ("before-page", DECLINE, "invite.decline@1"),
        ("before-password", media::MOVED, "identity.source@1"),
    ] {
        let nobody = Home::of(tag, Lifecycle::Running, Vec::new(), &[]).speaking(plugin, spoken);
        let refused = nobody.invite().await;
        let updating = format!("lemonfiber plugin update {}", plugin.plugin);
        assert!(
            refused.as_ref().is_err_and(|problem| problem
                .remedies
                .iter()
                .any(|remedy| remedy.detail.as_ref() == Some(&updating))),
            "{tag}: {refused:?}"
        );
        assert_eq!(code(refused), "INVITE-14", "{tag}");
        assert_eq!(times(&nobody, "invite"), 0, "{tag}");

        let tag = format!("{tag}-reset");
        let ana = Home::new(&tag, Lifecycle::Running, Vec::new()).speaking(plugin, spoken);
        assert_eq!(code(ana.reset(false, false).await), "INVITE-14", "{tag}");
        assert_eq!(times(&ana, "reset"), 0, "{tag}");
    }
}

/// A decline service from either minor of the contract that carries personal links has the
/// invitation made, and is told how a claimed account is told.
#[tokio::test]
async fn a_plugin_that_carries_personal_links_keeps_none_from_being_made() {
    for spoken in ["invite.decline@1.1", "invite.decline@1.2"] {
        let home = Home::of(spoken, Lifecycle::Running, Vec::new(), &[]).speaking(DECLINE, spoken);

        let made = home.invite().await;

        assert!(
            made.is_ok_and(|made| made.entry.link.is_some() && made.entry.reach_unknown),
            "{spoken}: nothing tells whether the page reaches the media server, and that is said"
        );
        let handed = home
            .http
            .requests()
            .into_iter()
            .find(|asked| asked.url.contains(media::declining("apply_invitations")));
        let body = handed.and_then(|asked| asked.body).unwrap_or_default();
        assert!(body.contains("claimed"), "{spoken}: {body}");
    }
}

/// A decline service that cannot be told to keep an account would remove one lemonfiber did not
/// make, so none is reset with it, nor anybody else invited beside one, and the command that
/// updates its plugin is named.
#[tokio::test]
async fn a_plugin_that_cannot_keep_an_account_resets_none_lemonfiber_did_not_make() {
    let updating = format!("lemonfiber plugin update {}", DECLINE.plugin);
    let home = Home::new("unkept", Lifecycle::Running, Vec::new());
    let home = home.speaking(DECLINE, "invite.decline@1.1");

    let refused = home.reset(false, false).await;

    assert!(
        refused.as_ref().is_err_and(|problem| problem
            .remedies
            .iter()
            .any(|remedy| remedy.detail.as_ref() == Some(&updating))),
        "{refused:?}"
    );
    assert_eq!(code(refused), "INVITE-21");
    assert!(home.changed().is_empty() && !home.offered());

    let home = Home::new("kept-beside", Lifecycle::Running, Vec::new());
    assert!(home.reset(false, false).await.is_ok());
    let home = home.speaking(DECLINE, "invite.decline@1.1");
    let bo = home
        .run(Command::Invite(Inviting {
            name: "bo".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }))
        .await;
    assert_eq!(
        bo.err().map(|problem| problem.code.as_str().to_owned()),
        Some("INVITE-21".to_owned())
    );
    assert_eq!(times(&home, "invite"), 0);
}

/// The page sets a password at the media server, so where the service behind it cannot reach that
/// server nobody is invited and nobody's password is reset, and the server is named with what
/// brings the two together.
#[tokio::test]
async fn a_page_that_cannot_reach_the_media_server_is_handed_to_nobody() {
    let (start, connect) = ("lemonfiber up --service jellyfin", "lemonfiber seed");
    for (tag, reaching, why, first) in [
        ("silent", Reaching::Silent, "does not answer it", start),
        (
            "refused",
            Reaching::Refused,
            "does not take the key",
            connect,
        ),
        ("unheld", Reaching::Unheld, "handed no key", connect),
    ] {
        let said = || {
            vec![(
                media::declining("reaches"),
                vec![media::answered(&reaching)],
            )]
        };
        let home = Home::of(tag, Lifecycle::Running, said(), &[]);
        let home = home.speaking(DECLINE, "invite.decline@1.3");

        let refused = home.invite().await;

        assert!(
            refused.as_ref().is_err_and(|problem| {
                problem.summary.contains("Jellyfin")
                    && problem.summary.contains(why)
                    && problem
                        .remedies
                        .first()
                        .is_some_and(|remedy| remedy.detail.as_deref() == Some(first))
            }),
            "{tag}: {refused:?}"
        );
        assert_eq!(code(refused), "INVITE-22", "{tag}");
        assert_eq!(times(&home, "invite"), 0, "{tag}");

        let tag = format!("{tag}-reset");
        let ana = Home::new(&tag, Lifecycle::Running, said());
        let ana = ana.speaking(DECLINE, "invite.decline@1.3");
        assert_eq!(code(ana.reset(false, false).await), "INVITE-22", "{tag}");
        assert_eq!(times(&ana, "reset"), 0, "{tag}");
    }
}

/// One that says it reaches the server hands out its link, and one that does not say is taken
/// for one that does not answer.
#[tokio::test]
async fn a_page_is_handed_out_once_its_service_says_it_reaches_the_media_server() {
    let saying = |answer| vec![(media::declining("reaches"), vec![answer])];
    let reached = saying(media::answered(&Reaching::Answered));
    let home = Home::of("reached", Lifecycle::Running, reached, &[]);
    let home = home.speaking(DECLINE, "invite.decline@1.3");

    let made = home.invite().await;

    assert!(made.is_ok_and(|made| made.entry.link.is_some() && !made.entry.reach_unknown));

    let home = Home::of("unsaid", Lifecycle::Running, saying(media::refusing()), &[]);
    let home = home.speaking(DECLINE, "invite.decline@1.3");
    assert_eq!(code(home.invite().await), "INVITE-18");
    assert_eq!(times(&home, "invite"), 0);
}

/// Without randomness there is no password nobody could guess, so nobody is offered anything.
#[tokio::test]
async fn a_machine_without_randomness_offers_nothing() {
    let nobody = Home::of("undrawn", Lifecycle::Running, Vec::new(), &[]).without_randomness();
    assert_eq!(code(nobody.invite().await), "INVITE-20");
    assert_eq!(times(&nobody, "invite"), 0);

    let ana = Home::new("undrawn-reset", Lifecycle::Running, Vec::new()).without_randomness();
    assert_eq!(code(ana.reset(false, false).await), "INVITE-20");
    assert_eq!(times(&ana, "reset"), 0);
}

/// A new account whose link the page would not open is taken back.
#[tokio::test]
async fn a_new_account_the_page_does_not_take_is_taken_back() {
    let refusing = vec![(
        media::declining("apply_invitations"),
        vec![media::refusing()],
    )];
    let home = Home::of("untaken-new", Lifecycle::Running, refusing, &[]);

    assert_eq!(code(home.invite().await), "INVITE-15");

    assert_eq!((times(&home, "invite"), times(&home, "withdraw")), (1, 1));
}

/// A reset whose link the page would not open says that it did not go through.
#[tokio::test]
async fn a_reset_the_page_does_not_take_afterwards_is_said() {
    let refusing = vec![(
        media::declining("apply_invitations"),
        vec![media::taken(), media::refusing()],
    )];
    let home = Home::new("untaken-reset", Lifecycle::Running, refusing);

    assert_eq!(code(home.reset(false, false).await), "INVITE-15");

    assert_eq!(times(&home, "reset"), 1);
}

/// Where it cannot be told whether somebody took up what they were offered, it is not offered
/// again.
#[tokio::test]
async fn an_offer_nobody_can_say_was_taken_up_is_not_made_again() {
    let once = vec![(
        media::identity("household"),
        vec![
            media::answered(&[media::member("9", "ana", true)]),
            Answer::Silent,
        ],
    )];
    let home = Home::new("untold", Lifecycle::Running, once);
    home.offering();

    assert_eq!(code(home.invite().await), "INVITE-17");

    assert_eq!((times(&home, "invite"), times(&home, "reset")), (0, 0));
}

/// A hold on the account after wrong passwords is lifted before its password is replaced.
#[tokio::test]
async fn a_reset_lifts_the_hold_on_the_account() {
    let held = LockedOuts {
        locks: vec![LockedOut {
            account: "9".to_owned(),
            name: Some("ana".to_owned()),
            administrator: false,
            at: 1,
            until: 2,
            standing: LockStanding::Held,
            aside: Some(HoldAside {
                provider: "a-provider-set-aside".to_owned(),
                allowed: 5,
            }),
            refused_since: None,
        }],
        ..LockedOuts::default()
    };
    let locks = vec![(media::declining("locks"), vec![media::answered(&held)])];
    let home = Home::new("held", Lifecycle::Running, locks);

    assert!(home.reset(false, false).await.is_ok());

    assert_eq!(home.asked("unhold"), ["9"]);
    assert_eq!(home.asked("reset"), ["9"]);
}

/// An account by the name of one whose making was cut off may be one somebody made by hand. Long
/// after an invitation runs out it is listed as not known, and reading the household or inviting
/// somebody else takes nothing back, switches nothing off and writes no offer of it.
#[tokio::test]
async fn an_account_by_the_name_of_one_cut_off_is_named_and_never_acted_on() {
    let by_hand = [Member {
        last_seen: None,
        ..media::member("9", "Ana", true)
    }];
    let home = Home::of("cut-off-by-hand", Lifecycle::Running, Vec::new(), &by_hand);
    let making = serde_json::json!({ "ana": moment(-90 * 24 * HOUR) });
    let held = serde_json::json!({ "format": 2, "offers": {}, "making": making });
    home.offers(&held.to_string());

    let listed = home.run(Command::Household { member: None }).await;

    let Ok(Outcome::Household(report)) = listed else {
        unreachable!("the household is listed: {listed:?}")
    };
    let entry = report.members.first().map(|member| member.entry.clone());
    let entry = entry.unwrap_or_default();
    assert_eq!(
        (entry.way_in, entry.link_until),
        (Some(WayIn::NotKnown), None)
    );
    let said = entry.way_said.unwrap_or_default();
    assert!(said.contains("lemonfiber reissue Ana"), "{said}");
    let bo = home
        .run(Command::Invite(Inviting {
            name: "bo".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }))
        .await;
    assert!(
        matches!(&bo, Ok(Outcome::Invitation(made)) if made.withdrawn.is_empty() && made.suspended.is_empty()),
        "{bo:?}"
    );
    assert_eq!((times(&home, "withdraw"), times(&home, "suspend")), (0, 0));
}

/// Reading the household once an invitation would have run out asks the media server to change
/// nothing about an account somebody made by hand under the name left in the note, whether or not
/// anybody was ever in it.
#[tokio::test]
async fn reading_the_household_changes_nothing_of_an_account_made_by_hand() {
    let changing = changing();
    for operation in [
        "invite",
        "withdraw",
        "suspend",
        "reset",
        "claimable",
        "allow",
    ] {
        let named = changing
            .iter()
            .any(|path| path.ends_with(&format!("/{operation}")));
        assert!(named, "{operation}: {changing:?}");
    }
    for seen in [None, media::member("9", "ana", true).last_seen] {
        let by_hand = [Member {
            last_seen: seen,
            ..media::member("9", "ana", true)
        }];
        let tag = format!("by-hand-read-{}", seen.is_some());
        let home = Home::of(&tag, Lifecycle::Running, Vec::new(), &by_hand);
        let making = serde_json::json!({ "ana": moment(-49 * HOUR) });
        let held = serde_json::json!({ "format": 2, "offers": {}, "making": making });
        home.offers(&held.to_string());

        let listed = home.run(Command::Household { member: None }).await;

        assert!(listed.is_ok(), "{listed:?}");
        assert!(times(&home, "household") > 0);
        assert!(home.changed().is_empty(), "{:?}", home.changed());
        assert!(!home.offered());
    }
}

/// Inviting somebody by that name gives the account no new password: it is refused, with the
/// command that does, and that command puts the account on record as offered.
#[tokio::test]
async fn an_account_by_the_name_of_one_cut_off_is_given_a_way_in_only_by_a_reissue() {
    let never_in = [Member {
        last_seen: None,
        ..media::member("9", "ana", true)
    }];
    let home = Home::of("cut-off-again", Lifecycle::Running, Vec::new(), &never_in);
    let making = serde_json::json!({ "ana": moment(-HOUR) });
    let held = serde_json::json!({ "format": 2, "offers": {}, "making": making });
    home.offers(&held.to_string());

    assert_eq!(code(home.invite().await), "INVITE-17");
    assert_eq!(times(&home, "reset"), 0);
    assert!(!home.offered());

    assert!(home.reset(false, false).await.is_ok());
    assert!(home.offered());
}

/// A request service that cannot end sessions is said to keep a lost device signed in, before it
/// is agreed to and after, and is not stopped for it.
#[tokio::test]
async fn a_request_service_that_cannot_end_sessions_is_said_to_keep_the_device() {
    for confirm in [false, true] {
        let tag = format!("lost-unending-{confirm}");
        let home = Home::new(&tag, Lifecycle::Running, Vec::new())
            .speaking(REQUESTS, "request.intake@1.3");

        let said = home.reset(true, confirm).await;

        let places = said.map(|said| said.entry.signed_out).unwrap_or_default();
        assert!(
            places
                .iter()
                .any(|one| one.said.contains("cannot be told to sign anybody out")),
            "{places:?}"
        );
        assert!(!home.ended());
    }
}

/// A one-time code is given beside the link where it is asked for.
#[tokio::test]
async fn a_code_is_given_beside_the_link() {
    let ana = [media::member("9", "ana", true)];
    let nobody: [Member; 0] = [];
    let household = vec![(
        media::identity("household"),
        vec![media::answered(&nobody), media::answered(&ana)],
    )];
    let home = Home::of("coded", Lifecycle::Running, household, &[]);

    let made = home.inviting(true).await;

    assert!(
        made.as_ref()
            .is_ok_and(|made| made.entry.link.is_some() && made.entry.code.is_some()),
        "{made:?}"
    );
}

/// A page that is no address somebody could open with their link is not sent to anybody.
#[tokio::test]
async fn a_page_with_no_place_for_the_link_is_not_sent() {
    let elsewhere = vec![(
        media::declining("page"),
        vec![media::answered(&"/invitation")],
    )];
    let home = Home::of("placeless", Lifecycle::Running, elsewhere, &[]);

    let refused = home.invite().await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|one| one.meaning.contains("Nothing was made or reset")),
        "{refused:?}"
    );
    assert_eq!(times(&home, "invite"), 0);
}

/// Where lemonfiber recorded no account of its own at the media server, nobody is offered
/// anything and setup is named.
#[tokio::test]
async fn a_media_server_nobody_set_up_offers_nothing() {
    let home = Home::new("unset", Lifecycle::Running, Vec::new())
        .without_an_engine()
        .unadministered();

    assert_eq!(code(home.invite().await), "INVITE-2");
}

/// Where what a reset does cannot be written down first, nobody's password is replaced.
#[tokio::test]
async fn a_reset_that_cannot_be_written_down_replaces_no_password() {
    for (tag, administers) in [("unwritten", false), ("unwritten-administrator", true)] {
        let mut ana = media::member("9", "ana", true);
        ana.access.administrator = administers;
        let home =
            Home::of(tag, Lifecycle::Running, Vec::new(), &[ana]).never_writing("accesses.json");

        let refused = home.reset(false, false).await;

        assert!(refused.is_err(), "{tag}");
        assert_eq!(times(&home, "reset"), 0, "{tag}");
    }
}

/// An account the media server refused to make, and does not hold, is off the record again.
#[tokio::test]
async fn an_account_that_was_not_made_leaves_nothing_on_record() {
    let refusing = vec![(media::identity("invite"), vec![media::refusing()])];
    let home = Home::of("unmade", Lifecycle::Running, refusing, &[]);

    let refused = home.invite().await.err();

    assert!(refused.is_some_and(|problem| problem
        .remedies
        .iter()
        .all(|remedy| !remedy.action.contains("may have been made all the same"))));
    let kept = std::fs::read_to_string(home.env.with_file_name("invitations.json"));
    assert!(
        kept.as_ref().is_ok_and(|kept| !kept.contains("ana")),
        "{kept:?}"
    );
    assert_eq!(times(&home, "withdraw"), 0);
}
