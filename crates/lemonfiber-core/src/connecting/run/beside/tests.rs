use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::gating::{Decline, Gate};
use lemonfiber_fixtures::support::Recording;

use super::super::tests::{
    agreed, connecting, given_up, kept, machine, serving, told, unguarded, who, ID,
};
use crate::app::admitting::{admitted, Answer, Asked, Calling, Carried, Offered, Opened};
use crate::app::{Ctx, Outcome, Shelf, Viewing, Whom};
use crate::app_keys::{DECLINE_APP, GATE_APP, MINTED_FOR};
use crate::error::codes::connect as codes;
use crate::error::codes::play::NOBODY_WATCHES_NOW;
use crate::model::ConnectionStanding;
use crate::ports::process::Output;
use crate::ports::service::{Gated, Signed, Target};
use crate::test_support::guards::{with_decline, with_gate, DECLINE};

/// The key of lemonfiber's own server each guard holds before.
const OUR_KEY: &str = "a-key-of-our-own";

/// The gate's route to the media server.
fn to_the_server() -> Gated {
    Gated {
        target: Target::MediaServer {
            pins: vec!["ab".repeat(32)],
        },
        path: "jellyfin".to_owned(),
        address: "https://jellyfin:8920".to_owned(),
        majors: vec![10],
        credential: OUR_KEY.to_owned(),
        tokens: Vec::new(),
    }
}

/// The machine `name` beside `gate` and `decline`, noting at each start whether either still
/// holds [`OUR_KEY`].
fn beside(
    name: &str,
    http: &Arc<lemonfiber_fixtures::http::Fake>,
    (gate, decline): (&Arc<Gate>, &Arc<Decline>),
) -> (Ctx, Arc<Mutex<Vec<bool>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (noted, at_gate, at_decline) = (Arc::clone(&seen), Arc::clone(gate), Arc::clone(decline));
    let runner = Arc::new(
        Recording::answering(Ok(Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        }))
        .on("up", move || {
            let routed = at_gate.routes().iter().any(|one| one.credential == OUR_KEY);
            let held = at_decline.key().as_deref() == Some(OUR_KEY);
            if let Ok(mut noted) = noted.lock() {
                noted.push(routed || held);
            }
        }),
    );
    let ctx = unguarded(name, http, &runner);
    (with_decline(with_gate(ctx, gate), decline), seen)
}

/// Whether the key of lemonfiber's own server was still held at any start of `seen`, of which
/// there were some.
fn ever_held(seen: &Mutex<Vec<bool>>) -> bool {
    let seen = seen.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert!(!seen.is_empty(), "something was started");
    seen.contains(&true)
}

/// Neither the gate nor the decline service holds a key of lemonfiber's own server at any moment
/// something is started once the operator said yes.
#[tokio::test(start_paused = true)]
async fn no_service_beside_it_holds_our_key_when_another_server_takes_the_place() {
    let http = serving(who(ID, true), &[]);
    let pin = "ab".repeat(32);
    let gate = Arc::new(Gate::admitting(vec![to_the_server()]));
    let decline = Arc::new(Decline::holding(OUR_KEY, &[&pin]));
    let (ctx, seen) = beside("beside-let-go", &http, (&gate, &decline));

    assert!(agreed(&ctx).await.is_ok());

    assert!(!ever_held(&seen));
    assert_eq!(decline.pins(), [pin]);
    assert!(given_up(&ctx, &http).await.is_ok());
    assert!(!ever_held(&seen), "nor on the way back");
}

/// A service that cannot be told to let go of its key refuses the yes, with nothing changed.
#[tokio::test(start_paused = true)]
async fn a_holder_that_does_not_answer_refuses_the_yes() {
    let pin = "ab".repeat(32);
    let holding = || Decline::holding(OUR_KEY, &[&pin]);
    let admitting = || Gate::admitting(vec![to_the_server()]);
    for (tag, gate, decline) in [
        ("beside-gate", admitting().refusing(&["admit"]), holding()),
        ("beside-decline", admitting(), holding().refusing(&["hold"])),
    ] {
        let http = serving(who(ID, true), &[]);
        let (gate, decline) = (Arc::new(gate), Arc::new(decline));
        let (ctx, _) = beside(tag, &http, (&gate, &decline));

        let refused = agreed(&ctx).await.err();

        assert_eq!(refused, Some(codes::CREDENTIAL_BESIDE), "{tag}");
        assert!(!kept(&ctx), "{tag}");
    }
}

/// Every name lemonfiber mints a key under is one something says how to let go of.
#[test]
fn every_minted_key_has_a_rule_for_letting_go_of_it() {
    assert_eq!(MINTED_FOR, [DECLINE_APP, GATE_APP]);
}

/// Until the server let lemonfiber in, a member who signs in, comes back on their session, opens
/// their shelf or starts a title is told that nobody can watch now, in words that name no server,
/// and no right password of theirs is called wrong.
#[tokio::test(start_paused = true)]
async fn a_member_is_told_that_nobody_can_watch_while_the_server_is_changed() {
    let http = serving(who(ID, true), &[]);
    let mut ctx = machine("beside-member", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    ctx.asking = lemonfiber_fixtures::typing::Typing::answering("their-own-password");
    let whose = Whom::Named("ada".to_owned());

    let offered = Offered {
        name: Some("ada".to_owned()),
        claim: None,
        peer: None,
    };
    let signing_in = admitted(&ctx, Asked::Password(offered)).await.err();
    let title = crate::screening::viewed(
        &ctx,
        Viewing::Title {
            member: whose.clone(),
            id: "0".repeat(32),
        },
    )
    .await
    .err();
    let shelf = crate::app::held::asked(
        &ctx,
        Shelf {
            member: whose,
            most: 5,
        },
    )
    .await;
    let session = Opened::Member(Signed {
        id: "ada-id".to_owned(),
        token: "a-token".to_owned(),
    });
    let now = ctx.seams.clock.now();
    let random = ctx.seams.random.as_ref();
    let opened = ctx.admitting.sessions.opened(random, now, session).await;
    let carried = Carried {
        offered: opened.map(|one| one.token),
        arrived: None,
        woken: false,
    };
    let back = admitted(&ctx, Asked::Caller(carried)).await;

    for refused in [signing_in, title] {
        assert_eq!(refused.map(|why| why.code), Some(NOBODY_WATCHES_NOW));
    }
    let Ok(Outcome::Held(shelf)) = shelf else {
        unreachable!("the shelf is answered")
    };
    assert_eq!(
        shelf.findings.first().map(|one| one.code),
        Some(NOBODY_WATCHES_NOW)
    );
    assert!(matches!(
        back,
        Ok(Outcome::Admitting(Answer::Caller(Calling::Changing)))
    ));
}

/// A server is not connected, nor offered, beside a decline service that cannot be told whose
/// locks it may take over there, and the plugin to update is named.
#[tokio::test(start_paused = true)]
async fn nothing_is_connected_beside_a_decline_service_that_cannot_be_told_whose_locks() {
    for (tag, spoken, refused) in [
        ("whose-first", &["invite.decline@1"][..], true),
        ("whose-older", &["invite.decline@1.1"], true),
        ("whose-unsaid", &[], true),
        ("whose-told", &["invite.decline@1.2"], false),
    ] {
        let http = serving(who(ID, true), &[]);
        let ctx = machine(tag, &http, &crate::test_support::egress::ran());
        let mut decline = DECLINE
            .installed()
            .unwrap_or_else(|| unreachable!("the bundle pins it"));
        for placed in &mut decline.services {
            placed.speaks = spoken.iter().map(|one| (*one).to_owned()).collect();
        }
        DECLINE.moved_in_as(&ctx, decline);

        let said = told(&ctx, &connecting(None)).await.map(|one| one.standing);

        let wanted = if refused {
            Err(codes::DECLINE_TOO_OLD)
        } else {
            Ok(ConnectionStanding::Offered)
        };
        assert_eq!(said, wanted, "{tag}");
        assert!(!kept(&ctx), "{tag}");
    }
}
