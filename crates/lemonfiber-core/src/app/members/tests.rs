use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake as Transport};
use lemonfiber_sidecar::TokenHash;

use super::{household, is_lemonfibers_own, judged, stands, Stands};
use crate::accesses::{Chosen, TakenUp, Way};
use crate::app::Ctx;
use crate::ports::service::{ClaimMade, ClaimedAt, Claiming, Claims, Signed};
use crate::test_support::guards::{with_decline, Decline};
use crate::test_support::{a_context, a_password, json, media, nowhere};

/// A context over the repository's stack, with an env file of the test's own, its media
/// server moved into its plugin where `moved`, and the server answering every sign-in as
/// the member it knows.
fn ctx_with(tag: &str, moved: bool) -> (Ctx, Arc<Transport>) {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("members-{tag}"));
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let signed = Some(Signed {
        id: "a7f3".to_owned(),
        token: "a-session".to_owned(),
    });
    let transport = Transport::by_path(vec![(
        media::identity("whoever"),
        Answer::reply(200, json(&signed)),
    )]);
    let mut context = a_context()
        .holding(dir_scratch)
        .engine(Arc::new(media::running()))
        .build()
        .with_http(transport.clone());
    context.settings.env_file = Some(dir.join(".env"));
    if moved {
        media::moved_in(&context);
    }
    (context, transport)
}

/// The household that comes back is the moved server's, asked over its contracts at the
/// adapter the host reaches on its loopback.
#[tokio::test]
async fn a_stack_whose_media_server_moved_in_has_a_household_to_ask() {
    let (context, transport) = ctx_with("held", true);

    let Some(held) = household(&context).await else {
        unreachable!("a stack whose media server moved in has a household")
    };
    let signed = held.whoever("ana", &a_password(), "a-device").await;

    assert_eq!(
        signed.ok().flatten().map(|signed| signed.id).as_deref(),
        Some("a7f3")
    );
    assert!(transport.request().is_some_and(|asked| asked
        .url
        .starts_with(&format!("http://127.0.0.1:{}", media::PORT))
        && asked.url.ends_with(media::identity("whoever"))));
}

/// A stack whose media server speaks no contract has no household to ask.
#[tokio::test]
async fn a_stack_whose_media_server_has_not_moved_has_no_household() {
    let (context, _) = ctx_with("unmoved", false);

    assert!(household(&context).await.is_none());
}

#[tokio::test]
async fn a_stack_whose_manifest_cannot_be_read_has_no_household() {
    let (context, _) = ctx_with("unread", true);
    let context = Ctx {
        stack: nowhere(),
        ..context
    };

    assert!(household(&context).await.is_none());
}

/// A context whose record holds one offer for account `a7f3`, running out `lapses_in`
/// hours from now — in the past where negative.
fn offered(tag: &str, lapses_in: i64) -> Ctx {
    let (context, _) = ctx_with(tag, false);
    let offers: crate::invitation::Offers = [(
        "a7f3".to_owned(),
        crate::invitation::Offer {
            offered: context.hours_ago(48 - lapses_in),
            lapses: context.hours_ago(-lapses_in),
            claim: None,
            sealed: None,
            code: false,
            unfinished: false,
            made: true,
        },
    )]
    .into_iter()
    .collect();
    crate::app::record::keep_beside(&context, crate::invitation::RECORD, &offers);
    context
}

/// What the record holds now.
fn on_record(context: &Ctx) -> crate::invitation::Offers {
    crate::app::record::beside(context, crate::invitation::RECORD)
}

#[tokio::test]
async fn an_account_never_offered_is_in_the_household() {
    let context = offered("never-offered", 1);

    assert_eq!(stands(&context, "b9c1").await, Stands::In);
    assert!(on_record(&context).contains_key("a7f3"));
}

/// A context whose record holds an offer on `a7f3` lapsing `lapses_in` hours from now, its
/// secret `a-secret`, over a stack of its own whose decline service is `decline`.
fn invited(tag: &str, lapses_in: i64, decline: Decline) -> Ctx {
    let context = offered(tag, lapses_in);
    let mut offers = on_record(&context);
    if let Some(offer) = offers.get_mut("a7f3") {
        offer.claim = Some(TokenHash::of("a-secret"));
    }
    crate::app::record::keep_beside(&context, crate::invitation::RECORD, &offers);
    with_decline(context, &Arc::new(decline))
}

/// A decline service with one claim made with `secret` on record.
fn claimed_with(secret: &str, finished: bool) -> Decline {
    let made = ClaimMade {
        token: TokenHash::of(secret).as_str().to_owned(),
        account: "a7f3".to_owned(),
        name: "ana".to_owned(),
        at: 1,
        by: ClaimedAt::Page,
        finished,
    };
    let claims = Claims {
        claims: vec![made],
        codes: Vec::new(),
    };
    Decline::default().claiming(Claiming::Used, claims)
}

/// Somebody who chose a password on the page is in from that moment, though nothing has read
/// the household since, and is judged against their invitation no more. One whose window has
/// closed since is in as well: they chose it while it stood.
#[tokio::test]
async fn somebody_who_chose_a_password_with_the_invitation_is_in() {
    for lapses_in in [1, -1] {
        let context = invited("chose", lapses_in, claimed_with("a-secret", true));

        assert_eq!(stands(&context, "a7f3").await, Stands::In);
        assert!(on_record(&context).is_empty(), "the offer was not closed");
    }
}

/// A claim of an older invitation, one only begun, and a service that does not answer say
/// nothing of this one, so nobody is in on them and the offer stands.
#[tokio::test]
async fn nobody_is_in_on_a_claim_that_is_not_known_to_be_this_ones() {
    for decline in [
        claimed_with("an-older-secret", true),
        claimed_with("a-secret", false),
        claimed_with("a-secret", true).refusing(&["claims"]),
    ] {
        let context = invited("not-chosen", 1, decline);

        assert_ne!(stands(&context, "a7f3").await, Stands::In);
        assert!(on_record(&context).contains_key("a7f3"));
    }
}

#[tokio::test]
async fn an_offer_with_no_secret_and_no_household_to_ask_is_not_known() {
    let context = offered("unasked", 1);

    assert_eq!(stands(&context, "a7f3").await, Stands::NotKnown);
}

#[tokio::test]
async fn a_record_of_offers_that_cannot_be_read_lets_nobody_in() {
    let context = offered("unreadable", 1);
    if let Some(env) = context.settings.env_file.as_deref() {
        let _ = std::fs::write(env.with_file_name(crate::invitation::RECORD), "[7]");
    }

    assert_eq!(stands(&context, "b9c1").await, Stands::NotKnown);
}

/// What is known of an account whose invitation stands or ran out, against how its holder
/// stands. A password that was only begun to be chosen lets nobody in.
#[test]
fn only_a_password_chosen_to_the_end_makes_somebody_a_member() {
    let chosen = |finished| {
        TakenUp::Yes(Chosen {
            at: crate::instant::Instant::from_seconds(1),
            by: Way::MediaServer,
            finished,
        })
    };
    for (taken_up, lapsed, said) in [
        (chosen(true), false, Stands::In),
        (chosen(true), true, Stands::In),
        (chosen(false), false, Stands::NotKnown),
        (TakenUp::No, false, Stands::OnlyInvited),
        (TakenUp::No, true, Stands::RanOut),
        (TakenUp::NotKnown, false, Stands::NotKnown),
        (TakenUp::NotKnown, true, Stands::NotKnown),
    ] {
        assert_eq!(judged(taken_up, lapsed), said, "{taken_up:?} {lapsed}");
    }
}

/// An offer that was cut off before its account held its password opens nothing, whatever is
/// recorded of a password being chosen since.
#[tokio::test]
async fn an_offer_that_was_cut_off_opens_nothing() {
    let context = offered("unfinished", 47);
    let mut offers = on_record(&context);
    if let Some(offer) = offers.get_mut("a7f3") {
        offer.unfinished = true;
    }
    crate::app::record::keep_beside(&context, crate::invitation::RECORD, &offers);
    let member = crate::ports::service::Member {
        id: "a7f3".to_owned(),
        ..crate::ports::service::Member::default()
    };
    let chosen = Chosen {
        at: context.stamp(),
        by: Way::Page,
        finished: true,
    };
    assert!(crate::accesses::noted(&context, &member, &mut |access| {
        access.chosen = Some(chosen);
    })
    .is_ok());

    assert_eq!(stands(&context, "a7f3").await, Stands::Unfinished);
    assert_eq!(on_record(&context), offers, "the offer was closed on it");
}

/// Where a service outside the stack holds the accounts, whether somebody took their invitation
/// up is what it says of them, and nothing is asked of passwords.
#[tokio::test]
async fn an_account_held_elsewhere_stands_as_its_service_says() {
    for (tag, accepted, unfinished, lapses, stood) in [
        ("outside-in", true, false, 47, Stands::In),
        ("outside-in-cut-off", true, true, 47, Stands::In),
        ("outside-waiting", false, false, 47, Stands::OnlyInvited),
        ("outside-ran-out", false, false, -1, Stands::RanOut),
    ] {
        let (mut context, _) = ctx_with(tag, true);
        media::held_at(&context, "accounts.example");
        let transport = Transport::by_path(vec![(
            media::identity("household"),
            media::answered(&[media::member("a7f3", "ana", accepted)]),
        )]);
        context = context.with_http(transport.clone());
        let offers = serde_json::json!({"a7f3": {
            "offered": context.hours_ago(49), "lapses": context.hours_ago(-lapses),
            "unfinished": unfinished,
        }});
        let at = crate::app::targets::beside_env(&context, crate::invitation::RECORD);
        assert!(at.is_some_and(|at| std::fs::write(at, media::on_offer(&offers)).is_ok()));

        assert_eq!(stands(&context, "a7f3").await, stood, "{tag}");
        assert!(!transport.asked_for(media::identity("passwords_changed")));
    }
}

/// An account the media server no longer holds is not known to be anybody's, with no service to
/// say who took up its invitation.
#[tokio::test]
async fn an_account_the_media_server_does_not_hold_is_not_known() {
    let (context, _) = ctx_with("gone", true);
    let nobody: [crate::ports::service::Member; 0] = [];
    let context = context.with_http(Transport::by_path(vec![(
        media::identity("household"),
        media::answered(&nobody),
    )]));
    let offers = serde_json::json!({"a7f3": {
        "offered": context.hours_ago(1),
        "lapses": context.hours_ago(-47),
        "claim": TokenHash::of("a-secret").as_str(),
    }});
    let env = context.settings.env_file.clone().unwrap_or_default();
    let written = std::fs::write(
        env.with_file_name(crate::invitation::RECORD),
        media::on_offer(&offers),
    );
    assert!(written.is_ok(), "{written:?}");

    assert_eq!(stands(&context, "a7f3").await, Stands::NotKnown);
}

/// Where the media server does not say who is in the household, it is not known who is.
#[tokio::test]
async fn a_household_that_is_not_answered_for_leaves_everybody_not_known() {
    let context = offered("unanswered", 1);
    media::moved_in(&context);
    let transport = Transport::by_path(vec![(media::identity("household"), media::refusing())]);
    let context = context.with_http(transport.clone());

    assert_eq!(stands(&context, "a7f3").await, Stands::NotKnown);
    assert!(transport.asked_for(media::identity("household")));
}

/// lemonfiber's own account is the one it made where it is connected to somebody's own server,
/// nobody's before it is let in, and its own administrator once its own server is the one meant.
#[test]
fn lemonfibers_own_account_is_the_one_it_has_at_the_server_that_is_meant() {
    use crate::app::targets::connected::Connected;
    let (context, _) = ctx_with("own-account", false);
    let said =
        || ["Admin", "Lemonfiber-A1B2C3", "alice"].map(|name| is_lemonfibers_own(&context, name));
    let kept = |change: &mut dyn FnMut(&mut Connected)| {
        let written = crate::app::record::changed(
            &context,
            crate::config::paths::CONNECTED,
            &mut |held: &mut Option<Connected>| {
                if let Some(held) = held {
                    change(held);
                }
            },
        );
        assert!(written.is_ok());
    };

    assert_eq!(said(), [true, false, false], "its own server");
    crate::test_support::connected_as(&context, "jellyfin");
    assert_eq!(said(), [false, true, false], "a connected one");
    kept(&mut |held| held.returning = true);
    assert_eq!(said(), [true, false, false], "its own, on the way back");
    kept(&mut |held| (held.returning, held.account) = (false, None));
    assert_eq!(said(), [false, false, false], "one that has not let it in");
}
