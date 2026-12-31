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

/// A yes to a reset is none to a switching off, though the reset can no longer be made.
#[tokio::test]
async fn a_yes_to_a_reset_never_switches_an_account_off() {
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
