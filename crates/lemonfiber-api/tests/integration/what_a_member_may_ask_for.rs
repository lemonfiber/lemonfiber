//! What a household member gets once the door has named them.
//!
//! Its own file because it answers a different question from its neighbour. `door`
//! settles **who** is asking; this settles **what** that person may have, and the
//! two have different readers — somebody checking that a wrong password is refused
//! is not the person checking that a member cannot start the stack.
//!
//! The decision itself is proved where it is made, in `entitled`'s own tests, and
//! exactly. What is proved here is that every door reaches it: a read, an action and
//! a step of setup, each of which builds a command by its own route. A decision
//! nothing consults is the failure mode these exist against, and it is one a unit
//! test cannot see.

use lemonfiber_core::config::paths::GRANTS;
use lemonfiber_error::codes::admit::NOT_YOURS;
use lemonfiber_error::household::Words;

use crate::door;
use door::*;

/// The id the media server files the member under, and the account they sign in to.
pub(crate) const MEMBER: &str = "a7f3";

/// The name that member signs in with. The password beside it is built rather than
/// written, in `door`, for the reason every other one here is.
pub(crate) const WHO: &str = "ana";

/// A surface with a household in it, the headers a member's own session travels on,
/// and the directory its password is kept in.
pub(crate) async fn as_a_member(
    named: &str,
) -> (axum::Router, Vec<(&'static str, String)>, Scratch) {
    let kept = keeping(named);
    let (router, _, _) = door_with(
        Some(kept.path()),
        Recognising::knowing(MEMBER),
        not_the_token(),
    );
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, signed_in(router.clone()).await));
    (router, carried, kept)
}

/// The session a member is handed once they signed in at `router`.
pub(crate) async fn signed_in(router: axum::Router) -> String {
    let answer = asked(
        router,
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;
    assert_eq!(
        answer.status,
        StatusCode::OK,
        "the household knows this member and the door did not let them in"
    );

    let opened = session(&answer.body);
    assert!(!opened.is_empty(), "no session was handed out");
    opened
}

/// The same surface, carrying the token printed at the machine instead, and the
/// directory its password is kept in.
fn as_the_machine(named: &str) -> (axum::Router, Vec<(&'static str, String)>, Scratch) {
    let kept = keeping(named);
    let (router, token, _) = door_with(
        Some(kept.path()),
        Recognising::knowing(MEMBER),
        not_the_token(),
    );
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, token.as_str().to_owned()));
    (router, carried, kept)
}

/// Refused, and not emptied.
///
/// The distinction is the whole requirement. A report with nothing in it reads as
/// *there is nothing there*, and a member who drew that conclusion about their own
/// household would be wrong about it — so the answer has to be a refusal, and the
/// status has to say so.
#[tokio::test]
async fn a_member_is_refused_a_read_that_is_not_theirs() {
    let (router, carried, _kept) = as_a_member("member-refused-read").await;
    let answer = asked(router, "GET", "/api/version", &carried, "").await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    let words = Words::of(NOT_YOURS);
    assert!(
        answer.body.contains(NOT_YOURS.as_str()) && answer.body.contains(words.said),
        "a member was turned away without being told, in the household's words, that it \
         was not theirs: {}",
        answer.body
    );
}

/// Said plainly, where the door's own refusals are deliberately vague.
///
/// Those answer somebody who has proved nothing, and naming what was wrong would
/// help them guess again. This one answers somebody who proved who they are, so
/// there is nothing left to guess.
#[tokio::test]
async fn the_refusal_a_member_gets_is_not_the_one_a_stranger_gets() {
    let (router, carried, _kept) = as_a_member("member-two-refusals").await;
    let refused = asked(router.clone(), "GET", "/api/version", &carried, "").await;
    let stranger = asked(router, "GET", "/api/version", &from_here(), "").await;

    assert_eq!(refused.status, stranger.status, "both are forbidden");
    assert_ne!(
        refused.body, stranger.body,
        "a member who is not entitled and somebody carrying nothing were told the \
         same thing, so one of them was told something untrue"
    );
}

/// The one read that is theirs is let through rather than caught by the same net.
///
/// What it answers with is the core's business and is settled where the core is
/// tested; what matters here is that the gate did not stop it.
#[tokio::test]
async fn a_member_reaches_the_one_read_that_is_theirs() {
    let (router, carried, _kept) = as_a_member("member-own-read").await;
    let answer = asked(router, "GET", "/api/requests", &carried, "").await;

    assert_ne!(
        answer.status,
        StatusCode::FORBIDDEN,
        "the read a member opens the app to see was refused: {}",
        answer.body
    );
}

/// Their own viewing history is answered to them, as theirs, whoever the request named.
#[tokio::test]
async fn a_member_reads_their_own_viewing_history() {
    let (router, carried, _kept) = as_a_member("member-own-history").await;
    let answer = asked(
        router,
        "GET",
        "/api/watched?member=somebody-else",
        &carried,
        "",
    )
    .await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        answer.body.contains(r#""kind":"viewing-history""#),
        "{}",
        answer.body
    );
}

/// The household's subtitle languages are theirs to read, by name alone, so a flag of a
/// wrong subtitle can offer them.
#[tokio::test]
async fn a_member_reads_the_household_subtitle_languages_by_name() {
    let (router, carried, _kept) = as_a_member("member-subtitle-languages").await;
    let answer = asked(router, "GET", "/api/subtitles/languages", &carried, "").await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        answer.body.contains(r#""kind":"subtitle-languages""#),
        "{}",
        answer.body
    );
}

/// What they are playing is theirs too, and naming somebody else does not turn it into
/// a refusal: the command it reaches is narrowed to them, which `entitled` proves.
#[tokio::test]
async fn a_member_reaches_what_they_are_playing_whoever_they_named() {
    let (router, carried, _kept) = as_a_member("member-playing").await;
    for path in ["/api/playing", "/api/playing?member=bo"] {
        let answer = asked(router.clone(), "GET", path, &carried, "").await;
        assert_ne!(
            answer.status,
            StatusCode::FORBIDDEN,
            "{path} was refused to the member it answers for: {}",
            answer.body
        );
    }
}

/// What the stack can do is told to a member as it is theirs, through every layer a
/// run puts in front of it: the read that is theirs is available, and an action that
/// is not is said to be unpermitted rather than left out.
#[tokio::test]
async fn a_member_is_told_what_the_stack_can_do_as_it_is_theirs() {
    let (router, carried, _kept) = as_a_member("member-capabilities").await;
    let answer = asked(router, "GET", "/api/capabilities", &carried, "").await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        answer.body.contains(r#""/api/requests":"available""#),
        "{}",
        answer.body
    );
    assert!(
        answer.body.contains(r#""/api/actions/up":"unpermitted""#),
        "{}",
        answer.body
    );
}

/// The actions door reaches the same decision the reads door does.
///
/// A member starting the stack is the kind of thing the app would never offer and a
/// hand-written request would ask for anyway, which is the case the requirement is
/// about: the core refuses it, rather than the app having omitted the button.
#[tokio::test]
async fn a_member_is_refused_an_action_whatever_the_app_would_have_shown() {
    let (router, carried, _kept) = as_a_member("member-action").await;
    let answer = asked(router, "POST", "/api/actions/up", &carried, "{}").await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
}

/// A member's own progress is not refused at the door: it reaches the core, which here
/// answers that there is no stack to read the media server from.
#[tokio::test]
async fn a_members_progress_reaches_the_core_rather_than_a_refusal() {
    let (router, carried, _kept) = as_a_member("member-progress").await;
    let body = r#"{"id":"0123456789abcdef0123456789abcdef","position":1}"#;
    let answer = asked(router, "POST", "/api/actions/watched", &carried, body).await;

    assert_ne!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
    assert!(
        answer.body.contains(r#""code":"STACK-1""#),
        "{}",
        answer.body
    );
}

/// And so does setup, which builds its commands by a third route of its own.
#[tokio::test]
async fn a_member_is_refused_a_step_of_setup() {
    let (router, carried, _kept) = as_a_member("member-setup").await;
    let answer = asked(router, "GET", "/api/setup", &carried, "").await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
}

/// Nothing above narrowed what was already answered.
///
/// The same three doors, reached with the token printed at the machine, and none of
/// them refuses — so the gate turns away the person it was written for and nobody
/// else.
#[tokio::test]
async fn the_machine_is_refused_none_of_the_three() {
    let (router, carried, _kept) = as_the_machine("machine-unchanged");

    for (method, path, body) in [
        ("GET", "/api/version", ""),
        ("POST", "/api/actions/up", "{}"),
        ("GET", "/api/setup", ""),
    ] {
        let answer = asked(router.clone(), method, path, &carried, body).await;
        assert_ne!(
            answer.status,
            StatusCode::FORBIDDEN,
            "{path} was refused to the machine: {}",
            answer.body
        );
    }
}

/// A member whose household has gone quiet is refused, and told which fact it is.
///
/// Not the silence a stranger gets. They proved who they are and the question that
/// could not be answered is about the media server, so the sentence says that — the
/// thing to fix is the server, not their account, and a refusal that implied
/// otherwise would send somebody to change a password that was never wrong.
#[tokio::test]
async fn a_member_whose_household_went_quiet_is_told_what_could_not_be_checked() {
    let named = "member-unreachable-read";
    let household = Recognising::knowing(MEMBER);
    let kept = keeping(named);
    let (router, _, _) = door_with(Some(kept.path()), Arc::clone(&household), not_the_token());
    let answer = asked(
        router.clone(),
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK);
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, session(&answer.body)));

    household.go_dark();
    let refused = asked(router, "GET", "/api/requests", &carried, "").await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(
        refused
            .body
            .contains("Your library isn't working right now"),
        "a member was refused without being told their library is what could not be \
         asked: {}",
        refused.body
    );
    assert!(
        !refused.body.contains("no token, session or key"),
        "a member whose household went quiet was answered as somebody carrying \
         nothing: {}",
        refused.body
    );
}

/// The stream is a request like any other, and refuses the same way.
///
/// Its own guard, because it brings its own state and is merged outside the layer
/// that covers the rest — which is exactly the assembly mistake that would leave it
/// open while every other route was closed.
#[tokio::test]
async fn a_member_whose_household_went_quiet_is_refused_the_stream_too() {
    let named = "member-unreachable-stream";
    let household = Recognising::knowing(MEMBER);
    let kept = keeping(named);
    let (router, _, _) = door_with(Some(kept.path()), Arc::clone(&household), not_the_token());
    let answer = asked(
        router.clone(),
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, session(&answer.body)));

    household.go_dark();
    let refused = asked(router, "GET", "/api/events", &carried, "").await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(refused.body.contains("ADMIT-7"), "{}", refused.body);
    assert!(
        refused
            .body
            .contains("Your library isn't working right now")
            && !refused.body.contains("media server"),
        "a member was not told in the household's words: {}",
        refused.body
    );
}

/// The sign-in door stays open to somebody the household could not be asked about.
///
/// The whole reason unconfirmed is not nobody. A member whose media server was
/// restarting can sign in again the moment it answers, rather than being held out
/// by the same silence that turns away a stranger.
#[tokio::test]
async fn the_door_is_still_open_to_somebody_who_could_not_be_checked() {
    let named = "member-unreachable-door";
    let household = Recognising::knowing(MEMBER);
    let kept = keeping(named);
    let (router, _, _) = door_with(Some(kept.path()), Arc::clone(&household), not_the_token());
    let answer = asked(
        router.clone(),
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, session(&answer.body)));

    household.go_dark();
    // Carrying the unconfirmed session at the one path that opens without one. The
    // door answers about the pair offered rather than refusing the session, so a
    // household coming back is all it takes to be let in again.
    let again = asked(
        router,
        "POST",
        SESSION,
        &carried,
        &offering_as(WHO, &hers()),
    )
    .await;

    assert_ne!(
        again.status,
        StatusCode::FORBIDDEN,
        "the sign-in door refused somebody it had not been able to ask about: {}",
        again.body
    );
}

/// A member session on a build that has no household is one nothing can vouch for.
///
/// It cannot arise from signing in — a member proves themselves *to* a household —
/// so it is held directly here. The arm exists because a build can lose its
/// household between minting a session and answering with it, and the safe reading
/// of a session nothing can check is that nobody has been identified.
#[tokio::test]
async fn a_member_session_with_no_household_behind_it_is_unconfirmed() {
    let named = "member-no-household";
    let kept = keeping(named);
    let (router, _, admitting) = door(Some(kept.path()), not_the_token());
    let Some(opened) = admitting
        .sessions
        .opened(
            &not_the_token(),
            moment(),
            Opened::Member(lemonfiber_core::ports::service::Signed {
                id: MEMBER.to_owned(),
                token: "held".to_owned(),
            }),
        )
        .await
    else {
        unreachable!("a source that answers mints a session")
    };
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, opened.token));

    let refused = asked(router, "GET", "/api/requests", &carried, "").await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(refused.body.contains("ADMIT-7"), "{}", refused.body);
    assert!(
        refused
            .body
            .contains("Your library isn't working right now")
            && !refused.body.contains("media server"),
        "a member was not told in the household's words: {}",
        refused.body
    );
}

/// A handler reached without the guard having named anybody says so.
///
/// Driven directly, because the assembled surface cannot produce it: the guard
/// inserts the subject or refuses, so there is no request that arrives at a handler
/// carrying none. The arm exists for the assembly mistake rather than for a caller
/// — a route merged outside the layer that guards the rest — and it answers as what
/// it is, a request carrying nothing this run admits, rather than serving as though
/// somebody had proved something.
#[tokio::test]
async fn a_request_that_reached_a_handler_unnamed_is_not_served() {
    let Ok(mut carrying) = Request::builder().uri("/api/requests").body(()) else {
        unreachable!("the request a test writes is one that can be built")
    };
    carrying.extensions_mut().insert(Caller::Machine);
    let (mut named, ()) = carrying.into_parts();
    let (mut unnamed, ()) = {
        let Ok(bare) = Request::builder().uri("/api/requests").body(()) else {
            unreachable!("the request a test writes is one that can be built")
        };
        bare.into_parts()
    };

    // The refusal is a built response rather than a value, so each side is read for
    // what a caller would actually see.
    assert_eq!(
        Caller::from_request_parts(&mut named, &()).await.ok(),
        Some(Caller::Machine),
        "a request the guard named was not read as that caller"
    );
    assert_eq!(
        Caller::from_request_parts(&mut unnamed, &())
            .await
            .err()
            .map(|refusal| refusal.status()),
        Some(StatusCode::FORBIDDEN),
        "a handler reached without a subject served the request anyway"
    );
}

/// The stream refuses on its own, where nothing above it did.
///
/// Driven against the route merged **alone**, because that is the only arrangement
/// in which this check does anything: assembled correctly the outer guard answers
/// first, so a request never reaches the stream's own reading. It exists for the
/// arrangement staged here — a route that brings its own state and was merged
/// outside the layer covering the rest — and without it that mistake leaves the
/// stream open while every other route is closed.
#[tokio::test]
async fn the_stream_refuses_a_session_it_could_not_check_even_unguarded() {
    let named = "stream-alone";
    let household = Recognising::knowing(MEMBER);
    let kept = keeping(named);
    let (router, _, admitting) =
        door_with(Some(kept.path()), Arc::clone(&household), not_the_token());
    let answer = asked(
        router,
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK);
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, session(&answer.body)));

    household.go_dark();
    let refused = asked(stream_alone(&admitting), "GET", "/api/events", &carried, "").await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(refused.body.contains("ADMIT-7"), "{}", refused.body);
    assert!(
        refused
            .body
            .contains("Your library isn't working right now")
            && !refused.body.contains("media server"),
        "a member was not told in the household's words: {}",
        refused.body
    );
}

/// A member the household vouches for is let on to the stream and hears only what is
/// theirs, and the machine is let on as before.
///
/// The operator's stream carries their whole view — the dashboard, the log lines they
/// follow, what setup is doing — and none of it is narrowed to a member, so a member is
/// handed a stream of their own: their household row, their shelf and what they are
/// playing.
#[tokio::test]
async fn the_stream_tells_a_member_only_what_is_theirs() {
    let named = "stream-alone-open";
    let kept = keeping(named);
    let (router, token, admitting) = door_with(
        Some(kept.path()),
        Recognising::knowing(MEMBER),
        not_the_token(),
    );
    let answer = asked(
        router,
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, session(&answer.body)));

    let (status, kinds) = listened(stream_alone(&admitting), &carried, None, 3).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a member was not let on to the stream"
    );
    assert_eq!(kinds, a_members_kinds(), "{kinds:?}");
    // A stack that answers is said the same three ways as one that cannot be read.
    let answering = lemonfiber_testing::a_context().build();
    let (_, kinds) = listened(
        stream_reading(admitting.held(), answering),
        &carried,
        None,
        3,
    )
    .await;
    assert_eq!(kinds, a_members_kinds(), "{kinds:?}");

    let mut machine = from_here();
    machine.push((TOKEN_HEADER, token.as_str().to_owned()));
    let (status, _) = listened(stream_alone(&admitting), &machine, None, 0).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "the machine was not let on to the stream"
    );
}

/// Every route this surface serves, walked as a member.
///
/// None answers a member with a success except the reads that are theirs, and the
/// routes that are no command — a bundle and the logs — refuse them outright. A name
/// for work a member did not start is one this run never issued to them. A route
/// added later is walked by being added to the lists it is served from.
#[tokio::test]
async fn a_member_is_refused_every_route_that_is_not_theirs() {
    use lemonfiber_api::jobs::{A_JOB, FORGET};
    use lemonfiber_api::read::table::{
        BUNDLE, HELD, LOGS, OFFERED, REQUESTS, SUBTITLE_LANGUAGES, WATCHED,
    };

    let named = "member-every-route";
    let (router, carried, _kept) = as_a_member(named).await;
    let operator_only: Vec<(&str, String)> = vec![
        ("GET", LOGS.to_owned()),
        (
            "GET",
            BUNDLE.replace("{name}", "lemonfiber-support-2026-01-01T00-00-00Z.tar.gz"),
        ),
    ];
    for (method, path) in &operator_only {
        let answer = asked(router.clone(), method, path, &carried, "").await;
        assert_eq!(
            answer.status,
            StatusCode::FORBIDDEN,
            "{method} {path}: {}",
            answer.body
        );
    }
    for (method, path) in [("GET", A_JOB), ("DELETE", A_JOB), ("POST", FORGET)] {
        let path = path.replace("{job}", "anything");
        let answer = asked(router.clone(), method, &path, &carried, "").await;
        assert_eq!(
            answer.status,
            StatusCode::NOT_FOUND,
            "{method} {path}: {}",
            answer.body
        );
    }

    let mut walked: Vec<(&str, String)> = OFFERED
        .iter()
        .filter(|read| ![REQUESTS, HELD, SUBTITLE_LANGUAGES, WATCHED].contains(read))
        .map(|read| ("GET", (*read).to_owned()))
        .collect();
    walked.extend(
        lemonfiber_api::actions::OFFERED
            .iter()
            .map(|action| ("POST", format!("/api/actions/{action}"))),
    );
    walked.push(("GET", "/api/setup".to_owned()));
    for step in ["answer", "next", "back", "apply", "recover"] {
        walked.push(("POST", format!("/api/setup/{step}")));
    }
    for (method, path) in &walked {
        let answer = asked(router.clone(), method, path, &carried, "{}").await;
        assert!(
            !answer.status.is_success(),
            "{method} {path} answered a member with {}: {}",
            answer.status,
            answer.body
        );
    }
}

/// The envelope names the member it was bought by.
///
/// The one thing a client needs in order to draw the right application without
/// deciding for itself who is looking: the requirement that the application follow
/// the identity that signed in is unmeetable by an app that cannot read the
/// identity, because it would have to infer one.
#[tokio::test]
async fn the_session_a_member_buys_says_which_member() {
    let named = "member-named-on-the-wire";
    let kept = keeping(named);
    let (router, _, _) = door_with(
        Some(kept.path()),
        Recognising::knowing(MEMBER),
        not_the_token(),
    );
    let answer = asked(
        router,
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &hers()),
    )
    .await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(
        whose(&answer.body),
        Some(MEMBER.to_owned()),
        "a member signed in and the envelope did not say who they are: {}",
        answer.body
    );
}

/// The operator's envelope names nobody, which is what says they are the operator.
///
/// Absent rather than a second field saying which kind of person this is: two fields
/// can disagree, and the day they did a client would have to choose which to
/// believe.
#[tokio::test]
async fn the_session_the_operator_buys_names_nobody() {
    let named = "operator-named-on-the-wire";
    let kept = keeping(named);
    let (router, _, _) = door(Some(kept.path()), not_the_token());
    let answer = asked(router, "POST", SESSION, &from_here(), &offering(&chosen())).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(
        whose(&answer.body),
        None,
        "the operator's session named somebody: {}",
        answer.body
    );
}

/// An account nobody has claimed has no password, and signing in to it with an empty
/// one is an invitation being taken rather than a member proving who they are.
#[tokio::test]
async fn an_empty_password_opens_no_session() {
    let named = "member-empty-password";
    let kept = keeping(named);
    let (router, _, _) = door_with(
        Some(kept.path()),
        Recognising::knowing(MEMBER),
        not_the_token(),
    );
    let answer = asked(
        router,
        "POST",
        SESSION,
        &from_here(),
        &offering_as(WHO, &none_given()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
}

/// A member's grant and progress are answered in the reply to their own request: a
/// job's name is redeemed by the operator alone, so behind one the member would never
/// read the token their grant answers, and the operator would.
#[test]
fn a_members_viewing_is_answered_at_once() {
    use lemonfiber_api::actions::{answering, Answering};
    use lemonfiber_core::app::{Command, Viewing};
    let grant = Command::Viewing(Viewing::Grant {
        member: MEMBER.to_owned(),
        device: "a-phone-0123".to_owned(),
    });
    assert_eq!(answering(&grant), Answering::Now);
}

/// A member's choice of how to be told, and a phone's confirming a wake, are answered in
/// the reply to their own request, refusal included: a job's name is redeemed by the
/// operator alone, so behind one a member would never read why their choice was refused.
#[test]
fn a_members_choice_of_how_to_be_told_is_answered_at_once() {
    use lemonfiber_api::actions::{answering, Answering};
    use lemonfiber_core::app::Command;
    use lemonfiber_core::notify::configuring::Asked as Notifying;
    use lemonfiber_core::push::run::Asked as Pushing;
    let choose = Command::Notify(Notifying::Choose {
        member: MEMBER.to_owned(),
        backends: Vec::new(),
    });
    let woken = Command::PushEndpoints(Pushing::Woken {
        name: "pixel".to_owned(),
        id: "1".to_owned(),
        owner: Some(MEMBER.to_owned()),
    });
    assert_eq!(answering(&choose), Answering::Now);
    assert_eq!(answering(&woken), Answering::Now);
}

/// A member's grant to play is renewed by a request of theirs that was let through, and
/// left as it was by one that was refused.
#[tokio::test]
async fn only_a_request_let_through_renews_a_members_grant() {
    let kept = keeping("member-renews");
    let ctx = keeping_at(
        world(Some(kept.path().to_path_buf()), not_the_token()),
        kept.path(),
    );
    let (router, _) = surface(ctx, &housed(Recognising::knowing(MEMBER)));
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, signed_in(router.clone()).await));
    let grants = kept.path().with_file_name(GRANTS);
    let long_ago = serde_json::json!({ MEMBER: "2000-01-01" }).to_string();
    assert!(std::fs::write(&grants, &long_ago).is_ok());
    let held = || std::fs::read_to_string(&grants).unwrap_or_default();

    let refused = asked(router.clone(), "GET", "/api/version", &carried, "").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(held(), long_ago, "a refused request renewed the grant");

    let answer = asked(router, "GET", "/api/requests", &carried, "").await;
    assert_ne!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
    assert!(
        held().contains(MEMBER) && !held().contains("2000-01-01"),
        "a request let through left the grant unrenewed: {}",
        held()
    );
}
