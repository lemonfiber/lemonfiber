//! Over the web API a reset is two requests: what it comes to, and the offer of that answer as
//! the yes. Nothing else takes a password off.

use lemonfiber_core::app::{AskedWhere, Command, Outcome, Reissuing};
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::{DeviceShutOut, ShutOutBy};
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_testing::{media, requests};

use crate::common::losing::Home;

/// How often the media server was asked to reset anybody in `home`.
fn resets(home: &Home) -> usize {
    media::asked(&home.http.requests(), "reset").len()
}

/// Whoever only asks what a reset comes to is told that and changes nothing, however often, a
/// lost device's included. The offer of that answer does it.
#[tokio::test]
async fn a_reset_is_said_until_its_own_offer_comes_back() {
    for (tag, lost) in [("web-reset", false), ("web-lost", true)] {
        let home = Home::new(tag, Lifecycle::Running, Vec::new());

        let first = home.reset_over_the_web(lost, None).await;
        let again = home.reset_over_the_web(lost, None).await;

        let offer = first.as_ref().ok().and_then(|said| said.offer.clone());
        assert!(offer.is_some(), "{tag}: {first:?}");
        assert_eq!(offer, again.ok().and_then(|said| said.offer), "{tag}");
        assert!(first.is_ok_and(|said| said.rehearsed && said.entry.link.is_none()));
        assert_eq!(resets(&home), 0, "{tag}");
        assert!(home.changed().is_empty() && !home.offered(), "{tag}");

        let done = home.reset_over_the_web(lost, offer.as_deref()).await;

        assert!(
            done.as_ref().is_ok_and(|done| !done.rehearsed
                && done.offer.is_none()
                && done.entry.link.is_some()),
            "{tag}: {done:?}"
        );
        assert_eq!(resets(&home), 1, "{tag}");
    }
}

/// The offer of one reset is no yes to another, nor is one that names nothing.
#[tokio::test]
async fn an_offer_for_something_else_resets_nobody() {
    let home = Home::new("web-moved", Lifecycle::Running, Vec::new());
    let said = home.reset_over_the_web(false, None).await;
    let offer = said.ok().and_then(|said| said.offer).unwrap_or_default();

    for (lost, answered) in [(true, offer.as_str()), (false, "yes"), (false, "")] {
        let refused = home.reset_over_the_web(lost, Some(answered)).await.err();

        assert_eq!(
            refused.as_ref().map(|problem| problem.code.as_str()),
            Some("REISSUE-13"),
            "{lost} {answered}"
        );
        let told = format!("{refused:?}");
        assert!(
            lost || !told.contains(&offer),
            "an offer nobody read: {told}"
        );
    }
    assert_eq!(resets(&home), 0);
    assert!(home.changed().is_empty() && !home.offered());
}

/// What `home` answers to a lost device over the web API with `offer` as the yes.
async fn shut_out(home: &Home, offer: Option<&str>) -> Result<DeviceShutOut, Box<Problem>> {
    let asked = Reissuing {
        lost: true,
        agreement: offer.map(str::to_owned),
        asked: AskedWhere::Surface,
        ..Reissuing::at_the_terminal("ana".to_owned())
    };
    match home.run(Command::Reissue(asked)).await? {
        Outcome::DeviceShutOut(said) => Ok(said),
        other => unreachable!("nothing can be reset here: {other:?}"),
    }
}

/// The page an invitation is answered on, not served.
fn unpaged() -> Vec<(&'static str, Vec<Answer>)> {
    vec![(media::declining("page"), vec![media::refusing()])]
}

/// The code `refused` was refused with.
fn code<T>(refused: Result<T, Box<Problem>>) -> Option<String> {
    let refused = refused.err();
    refused.map(|problem| problem.code.as_str().to_owned())
}

/// Where nothing can be reset the account is switched off only once that was agreed to: the
/// reading says why there is no new way in, that it is a switching off and what that means.
#[tokio::test]
async fn a_lost_devices_account_is_switched_off_only_by_the_offer_of_that() {
    let home = Home::new("web-lost-unpaged", Lifecycle::Running, unpaged());

    let would = shut_out(&home, None).await;

    let offer = would.as_ref().ok().and_then(|would| would.offer.clone());
    assert!(offer.is_some(), "{would:?}");
    assert!(would.is_ok_and(|would| would.rehearsed
        && would.does == ShutOutBy::SwitchOff
        && !would.why.is_empty()
        && would.said.contains("is switched off")
        && would.said.contains("ana cannot watch either")));
    assert!(home.changed().is_empty() && !home.ended());

    let done = shut_out(&home, offer.as_deref()).await;

    assert!(
        done.as_ref().is_ok_and(|done| !done.rehearsed
            && done.offer.is_none()
            && done.said.contains("account is switched off")),
        "{done:?}"
    );
    assert_eq!(home.asked("suspend"), ["9"]);
}

/// A yes to a reset that cannot even be begun is none to a switching off: what it was a yes to is
/// read again, and nothing is done.
#[tokio::test]
async fn a_yes_to_a_reset_that_cannot_begin_switches_nobody_off() {
    let whole = Home::new("web-lost-whole", Lifecycle::Running, Vec::new());
    let reset = whole.reset_over_the_web(true, None).await;
    let reset = reset.ok().and_then(|said| said.offer);
    assert!(reset.is_some());
    let home = Home::new("web-lost-since", Lifecycle::Running, unpaged());

    let refused = shut_out(&home, reset.as_deref()).await;

    assert_eq!(code(refused), Some("REISSUE-13".to_owned()));
    assert!(home.changed().is_empty() && !home.ended());
}

/// With a silent media server nothing is called a switching off: what ends here, what that costs
/// everybody else and what stays open are said, and a yes to the one is none to the other.
#[tokio::test]
async fn a_silent_media_server_leaves_only_what_ends_here() {
    let silent = vec![
        (media::identity("household"), vec![Answer::Silent]),
        (requests::intake("end_sessions"), vec![media::taken()]),
    ];
    let home = Home::new("web-lost-silent", Lifecycle::Running, silent);
    let answering = Home::new("web-lost-answering", Lifecycle::Running, unpaged());
    let switching = shut_out(&answering, None).await.ok();
    let switching = switching.and_then(|would| would.offer);

    let would = shut_out(&home, None).await;

    let offer = would.as_ref().ok().and_then(|would| would.offer.clone());
    let said = would.map(|would| (would.does, would.said)).ok();
    let (does, said) = said.unwrap_or((ShutOutBy::SwitchOff, String::new()));
    assert_eq!(does, ShutOutBy::EndHere);
    for told in [
        "everybody in the household signs in there again",
        "may still get in at the media server",
        "switch ana's account off in the media server itself",
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    assert!(!home.ended());
    assert_eq!(
        code(shut_out(&home, switching.as_deref()).await),
        Some("REISSUE-13".to_owned())
    );
    assert!(!home.ended());

    let done = shut_out(&home, offer.as_deref()).await;

    assert!(
        done.as_ref().is_ok_and(|done| !done.rehearsed
            && done.does == ShutOutBy::EndHere
            && done.said.contains("may still get in at the media server")),
        "{done:?}"
    );
    assert!(home.ended() && home.asked("suspend").is_empty());
}

/// A switching off the media server does not confirm is refused, with what was done at
/// lemonfiber all the same.
#[tokio::test]
async fn a_switching_off_that_is_not_confirmed_says_what_was_done() {
    let mut routes = unpaged();
    routes.push((media::identity("suspend"), vec![media::refusing()]));
    let home = Home::new("web-lost-still-on", Lifecycle::Running, routes);
    let offer = shut_out(&home, None).await.ok();
    let offer = offer.and_then(|would| would.offer);

    let refused = shut_out(&home, offer.as_deref()).await.err();

    let said = refused.map(|problem| (problem.code.as_str().to_owned(), problem.meaning));
    let (code, meaning) = said.unwrap_or_default();
    assert_eq!(code, "REISSUE-8");
    assert!(
        meaning.contains("ana is signed out of lemonfiber."),
        "{meaning}"
    );
}

/// Where nobody has that name there is nothing to agree to.
#[tokio::test]
async fn nobody_by_that_name_is_refused_without_a_reading() {
    let home = Home::of("web-lost-nobody", Lifecycle::Running, Vec::new(), &[]);

    let refused = shut_out(&home, None).await;

    assert!(refused.is_err() && home.changed().is_empty() && !home.ended());
}

/// One way a reset stops once it was agreed to.
struct Stops {
    /// What it is called.
    tag: &'static str,
    /// What answers so.
    routes: Vec<(&'static str, Vec<Answer>)>,
    /// Why there is no new way in.
    why: &'static str,
    /// What became of the password they had.
    password: &'static str,
}

/// Each step of a reset that something else answers, refused after the ones before it were taken.
fn each_step_refused() -> [Stops; 4] {
    let handing = |answers| vec![(media::declining("apply_invitations"), answers)];
    [
        Stops {
            tag: "stops-before",
            routes: handing(vec![media::refusing()]),
            why: "did not take what it was handed",
            password: "The password they had was not changed.",
        },
        Stops {
            tag: "stops-at-the-reset",
            routes: vec![(media::identity("reset"), vec![media::refusing()])],
            why: "did not finish resetting",
            password: "The password they had may have stopped working.",
        },
        Stops {
            tag: "stops-at-readying",
            routes: vec![(media::identity("claimable"), vec![media::refusing()])],
            why: "would not ready",
            password: "The password they had no longer works.",
        },
        Stops {
            tag: "stops-at-handing-over",
            routes: handing(vec![media::taken(), media::refusing()]),
            why: "its link would open nothing",
            password: "The password they had no longer works.",
        },
    ]
}

/// The yes to a reset for a lost device is the yes to keeping it out where the reset stops
/// halfway, which its reading says. So the account is switched off at once, and what is answered
/// is why, what became of the password and what is left: never that nothing was reset.
#[tokio::test]
async fn a_lost_devices_reset_that_stops_halfway_keeps_the_device_out_at_once() {
    for step in each_step_refused() {
        let home = Home::new(step.tag, Lifecycle::Running, step.routes);
        let read = home.reset_over_the_web(true, None).await.ok();
        let first = read
            .as_ref()
            .and_then(|read| read.entry.signed_out.first())
            .map(|place| place.said.clone())
            .unwrap_or_default();
        assert!(
            first.contains("cannot be finished, their account is switched off instead"),
            "{}: {first}",
            step.tag
        );
        let offer = read.and_then(|read| read.offer);

        let done = shut_out(&home, offer.as_deref()).await;

        let done = done.unwrap_or_else(|problem| unreachable!("{}: {problem:?}", step.tag));
        assert_eq!(done.does, ShutOutBy::SwitchOff, "{}", step.tag);
        assert!(!done.rehearsed && done.offer.is_none(), "{}", step.tag);
        assert!(done.why.contains(step.why), "{}: {}", step.tag, done.why);
        for told in [
            "account is switched off",
            step.password,
            step.why,
            "do this again: it switches the account on with a new way in",
        ] {
            assert!(
                done.said.contains(told),
                "{}: {told}: {}",
                step.tag,
                done.said
            );
        }
        assert!(!done.said.contains("nothing was reset"), "{}", step.tag);
        assert_eq!(home.asked("suspend"), ["9"], "{}", step.tag);
        assert!(home.ended(), "{}", step.tag);
    }
}

/// Where the account cannot be switched off either, that is the refusal, with why there is no
/// new way in and what became of the password.
#[tokio::test]
async fn a_lost_devices_reset_that_stops_and_cannot_switch_off_says_both() {
    let refusing = ["claimable", "suspend"]
        .map(|operation| (media::identity(operation), vec![media::refusing()]));
    let home = Home::new("stops-still-on", Lifecycle::Running, Vec::from(refusing));
    let offer = home.reset_over_the_web(true, None).await.ok();
    let offer = offer.and_then(|read| read.offer);

    let refused = shut_out(&home, offer.as_deref()).await.err();

    let said = refused.map(|problem| (problem.code.as_str().to_owned(), problem.meaning));
    let (code, meaning) = said.unwrap_or_default();
    assert_eq!(code, "REISSUE-8");
    for told in ["no longer works", "would not ready"] {
        assert!(meaning.contains(told), "{told}: {meaning}");
    }
}

/// An offer is good once: sent again it would end the password chosen since, and the link just
/// sent would open nothing.
#[tokio::test]
async fn an_offer_that_was_acted_on_resets_nobody_again() {
    let home = Home::new("web-again", Lifecycle::Running, Vec::new());
    let offer = home.reset_over_the_web(false, None).await.ok();
    let offer = offer.and_then(|read| read.offer);
    assert!(home
        .reset_over_the_web(false, offer.as_deref())
        .await
        .is_ok());

    let again = home.reset_over_the_web(false, offer.as_deref()).await;

    assert_eq!(code(again), Some("REISSUE-13".to_owned()));
    assert_eq!(resets(&home), 1);
}

/// Two yeses to one reading, sent at once, are one reset.
#[tokio::test]
async fn of_two_yeses_at_once_one_resets() {
    let home = Home::new("web-both", Lifecycle::Running, Vec::new());
    let offer = home.reset_over_the_web(false, None).await.ok();
    let offer = offer.and_then(|read| read.offer);

    let (one, other) = tokio::join!(
        home.reset_over_the_web(false, offer.as_deref()),
        home.reset_over_the_web(false, offer.as_deref())
    );

    assert_ne!(one.is_ok(), other.is_ok(), "{one:?} {other:?}");
    assert_eq!(code(one).or(code(other)), Some("REISSUE-13".to_owned()));
    assert_eq!(resets(&home), 1);
}

/// A password chosen since the reading, as lemonfiber's own record has it, is not ended by the
/// yes to that reading.
#[tokio::test]
async fn a_password_chosen_since_the_reading_is_not_ended() {
    let home = Home::new("web-chosen", Lifecycle::Running, Vec::new());
    let offer = home.reset_over_the_web(false, None).await.ok();
    let offer = offer.and_then(|read| read.offer);
    let at = lemonfiber_fixtures::ports::stamp(0);
    home.recorded(&format!(
        r#"{{"accounts":{{"9":{{"name":"ana","chosen":{{"at":"{at}Z","by":"page","finished":true}}}}}}}}"#
    ));

    let refused = home.reset_over_the_web(false, offer.as_deref()).await;

    assert_eq!(code(refused), Some("REISSUE-13".to_owned()));
    assert_eq!(resets(&home), 0);
}

/// A password chosen at the media server itself moves nothing lemonfiber reads, so a reading is
/// agreed to within a quarter of an hour or read again. One from later than now is no newer.
#[tokio::test]
async fn an_offer_is_good_for_a_quarter_of_an_hour() {
    for (tag, read_at, answered_at, resets_ana) in [
        ("web-in-time", 1_000, 1_900, true),
        ("web-too-late", 1_000, 1_901, false),
        ("web-from-later", 1_000, 999, false),
    ] {
        let home = Home::new(tag, Lifecycle::Running, Vec::new()).later(read_at);
        let offer = home.reset_over_the_web(false, None).await.ok();
        let offer = offer.and_then(|read| read.offer);
        let home = home.later(answered_at);

        let done = home.reset_over_the_web(false, offer.as_deref()).await;

        assert_eq!(done.is_ok(), resets_ana, "{tag}: {done:?}");
        if !resets_ana {
            assert_eq!(code(done), Some("REISSUE-13".to_owned()), "{tag}");
        }
        assert_eq!(resets(&home), usize::from(resets_ana), "{tag}");
    }
}

/// Without a lost device the same failures say which of them ended the password, too.
#[tokio::test]
async fn a_reset_that_stops_halfway_says_what_became_of_the_password() {
    for (step, told) in each_step_refused().into_iter().zip([
        "still works",
        "may have stopped working",
        "no longer works",
        "Nobody can sign in to the account",
    ]) {
        let tag = format!("{}-alone", step.tag);
        let home = Home::new(&tag, Lifecycle::Running, step.routes);
        let offer = home.reset_over_the_web(false, None).await.ok();
        let offer = offer.and_then(|read| read.offer);

        let refused = home.reset_over_the_web(false, offer.as_deref()).await.err();

        let refused = refused.map(|problem| (problem.summary, problem.meaning));
        let (summary, meaning) = refused.unwrap_or_default();
        assert!(summary.contains(step.why), "{tag}: {summary}");
        assert!(meaning.contains(told), "{tag}: {told}: {meaning}");
        assert!(home.asked("suspend").is_empty(), "{tag}");
    }
}
