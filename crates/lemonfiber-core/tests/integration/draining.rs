//! A teardown that lets the downloads finish, and a start of named services.
//!
//! Both are dispatched here rather than from a `#[cfg(test)]` module because both
//! are `async` and reach the download clients, and an async path exercised only
//! in-crate has its coverage counted from the copy that never ran.
//!
//! The wait is elapsed in virtual time. It looks again every ten seconds, and a
//! test that really waited would be one nobody runs — what matters is that it looks
//! again at all, and that it stops when there is nothing left to wait for.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::{Command, Ctx, Outcome, Teardown, Waiting, dispatch};
use lemonfiber_core::config::{Protocols, Settings};
use lemonfiber_core::ports::Narrator;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::http::Http;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_testing::torrent;

/// The services the `dl` form declares — the two download clients and the tunnel
/// one of them runs behind.
const DOWNLOADING: [&str; 3] = ["sabnzbd", "gluetun", "qbittorrent"];

/// A private environment file, at a scratch path unique to this case so concurrent tests
/// do not share one.
fn env_at(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let dir = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("drain-{name}"));
    dir.within(".env")
}

/// A context reaching the torrent client, moved into its plugin, over `http`, against the
/// stack this repository carries, saying what it waits for through `heard`.
fn ctx(http: Arc<dyn Http>, name: &str, heard: &Arc<Heard>) -> Ctx {
    let env = env_at(name);
    let ctx = lemonfiber_testing::a_context()
        .engine(Arc::new(
            Reporting::holding(&DOWNLOADING, Lifecycle::Running, Health::Healthy)
                .alongside(torrent::running()),
        ))
        .filesystem(lemonfiber_fixtures::files::Files::empty())
        // Faked so a start's port pre-flight never reaches a real daemon: what else is
        // running on the machine a test happens to run on is not a fact the test is about.
        .images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .settings(Settings {
            protocols: Protocols::both(),
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build()
        .with_http(http)
        .with_narrator(Arc::clone(heard) as Arc<dyn Narrator>)
        .with_patience(Duration::ZERO);
    torrent::moved_in(&ctx);
    ctx
}

/// The forms an operator names.
fn named(forms: &[&str]) -> Vec<String> {
    forms.iter().map(|form| (*form).to_owned()).collect()
}

/// The envelope a dispatched command renders, or nothing where it refused.
fn rendered(outcome: Result<Outcome, Box<lemonfiber_core::error::Problem>>) -> Option<String> {
    outcome
        .ok()
        .and_then(|outcome| outcome.envelope().to_json())
}

#[tokio::test(start_paused = true)]
async fn a_teardown_asked_to_wait_holds_on_until_nothing_is_coming_down() {
    // The torrent client answers with the same torrent still coming down twice, and then
    // with one that has finished: something to wait for, a look that has no news,
    // and an end.
    let (at, coming) = torrent::transfers(&[torrent::carrying()]);
    let (_, finished) = torrent::transfers(&[torrent::finished()]);
    let fake = Fake::by_path_in_turn(vec![(at, vec![coming.clone(), coming, finished])]);
    let heard = Arc::new(Heard::default());
    let context = ctx(Arc::clone(&fake) as Arc<dyn Http>, "waiting", &heard);

    let envelope = rendered(
        dispatch(
            Command::Down(Teardown {
                forms: named(&["dl"]),
                wait: Waiting::ForTheDownloads,
            }),
            &context,
        )
        .await,
    );

    let said = heard.said();
    // Once, not once per look: a line repeated every ten seconds is one whoever is
    // reading scrolls past, and the moment it has news is the moment a count changes.
    assert_eq!(
        said.iter()
            .filter(|line| line.contains("waiting for 1 download to finish"))
            .count(),
        1,
        "the wait says what it is waiting for, and says it once: {said:?}"
    );
    assert_eq!(
        said.last().map(String::as_str),
        Some("downloads finished — stopping now"),
        "and says so when there is nothing left: {said:?}"
    );
    assert!(
        envelope.is_some_and(|rendered| rendered.contains("\"action\":\"down\"")),
        "and the teardown it was in front of still happened"
    );
}

/// A client that never answers ends the wait, and the teardown behind it stops nothing.
#[tokio::test(start_paused = true)]
async fn a_teardown_whose_client_never_answers_is_refused_and_stops_nothing() {
    let heard = Arc::new(Heard::default());
    let mut context = ctx(Fake::silent(), "never-answers", &heard);
    let runner = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
        lemonfiber_core::ports::process::Output {
            status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
        },
    )));
    context.seams.runner = Arc::clone(&runner) as Arc<dyn lemonfiber_core::ports::process::Runner>;

    let refused = dispatch(
        Command::Down(Teardown {
            forms: named(&["dl"]),
            wait: Waiting::ForTheDownloads,
        }),
        &context,
    )
    .await
    .err();

    assert_eq!(
        refused.map(|why| why.code),
        Some(lemonfiber_core::error::codes::life::CLIENT_SILENT)
    );
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
    assert!(
        heard.said().iter().any(|line| line.contains("qbittorrent")),
        "{:?}",
        heard.said()
    );
}

#[tokio::test]
async fn a_teardown_that_was_not_asked_to_wait_asks_the_clients_nothing() {
    // The ordinary teardown. Going to the network to discover there is nothing to
    // wait for would put a request on the common path for the sake of a question
    // nobody asked.
    let fake = Fake::silent();
    let heard = Arc::new(Heard::default());
    let context = ctx(Arc::clone(&fake) as Arc<dyn Http>, "not-waiting", &heard);

    let envelope = rendered(
        dispatch(
            Command::Down(Teardown {
                forms: named(&["dl"]),
                wait: Waiting::Never,
            }),
            &context,
        )
        .await,
    );

    assert!(envelope.is_some(), "the teardown happened");
    assert!(
        fake.requests().is_empty(),
        "and no download client was asked anything"
    );
    let said = heard.said();
    assert!(
        said.iter()
            .all(|line| line.starts_with("this takes services")),
        "and nothing was narrated about a wait that never happened: {said:?}"
    );
}

#[tokio::test]
async fn starting_named_services_runs_the_start_compose_spells_that_way() {
    let heard = Arc::new(Heard::default());
    let context = ctx(Fake::silent(), "start", &heard);

    let envelope = rendered(
        dispatch(
            Command::Start {
                forms: named(&["dl"]),
                services: vec!["sabnzbd".to_owned()],
            },
            &context,
        )
        .await,
    );

    let envelope = envelope.unwrap_or_default();
    assert!(
        envelope.contains("\"action\":\"up\""),
        "it is a start, and reports as one: {envelope}"
    );
    assert!(
        envelope.contains(r#""--","sabnzbd"],"#),
        "and the command it ran names the services rather than the form: {envelope}"
    );
}
