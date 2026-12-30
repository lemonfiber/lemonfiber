//! What a client that holds the stream open is told, and when.
//!
//! Driven from outside the crate, because an asynchronous path exercised from
//! inside it is one no coverage view can account for. Time is moved rather than
//! waited on: a fifteen-second beat has to be proved, and a test that waits a
//! quarter of a minute for it is a test somebody eventually deletes.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Response, StatusCode};
use futures_util::StreamExt;
use lemonfiber_api::events::dashboard::Dashboard;
use lemonfiber_api::events::live::{Gathers, Live, TICK};
use lemonfiber_api::events::saying::Saying;
use lemonfiber_api::events::stepping::Stepping;
use lemonfiber_api::events::wire::{Event, EventKind, Rendered, BEAT, BEAT_SAID};
use lemonfiber_api::events::{routes, stream, Streaming, LAST_EVENT_ID, PATH};
use lemonfiber_api::guard::{Token, TOKEN_HEADER};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::ports::{Clock as _, Narrator as _};
use lemonfiber_core::walkthrough::{Line, Narrator as _};
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::ports::{Chance, Idle, Stopped};
use tokio::time::Instant;

/// Bytes this run's token is minted from.
///
/// Cycled to whatever width is asked for: a source that answers short mints no
/// token at all, and every listener here would be refused rather than answered.
fn given() -> Chance {
    Chance::cycling()
}

/// More than a listener may fall behind by before it is cut loose.
const FLOOD: usize = 200;

/// A source that says which gather this was, and counts how often it was asked.
struct Counting(AtomicUsize);

#[async_trait]
impl Gathers for Counting {
    async fn gather(&self, _joined: bool) -> Vec<Rendered> {
        let at = self.0.fetch_add(1, Ordering::SeqCst);
        Rendered::of(EventKind::Dashboard, &at)
            .into_iter()
            .collect()
    }
}

/// A source with nothing to say, which must leave the stream silent rather than
/// make it say something that was not gathered.
struct Mute;

#[async_trait]
impl Gathers for Mute {
    async fn gather(&self, _joined: bool) -> Vec<Rendered> {
        Vec::new()
    }
}

/// One server, and the stream it is holding open.
struct Serving {
    /// What answering a request takes, where the token could be minted.
    streaming: Option<Arc<Streaming>>,
    /// The one gather everyone listening hears.
    live: Arc<Live>,
}

impl Serving {
    /// A server opening now, with a token a test can carry.
    fn opening() -> Self {
        let live = Arc::new(Live::opening(Stopped::at(0)));
        let streaming = Token::mint(&given()).map(|token| {
            Arc::new(Streaming {
                token: Arc::new(token),
                bound: lemonfiber_api::guard::Binding::here(8471),
                live: Arc::clone(&live),
                reading: Arc::new(crate::idle::ctx()),
            })
        });
        Self { streaming, live }
    }

    /// This run's token, as a caller must send it back.
    fn token(&self) -> String {
        self.streaming
            .as_ref()
            .map_or_else(String::new, |streaming| streaming.token.as_str().to_owned())
    }

    /// What a request saying these headers is answered with.
    async fn answering(&self, said: &[(&str, &str)]) -> Option<Response<Body>> {
        let streaming = self.streaming.clone()?;
        Some(stream(State(streaming), None, saying(said)).await)
    }
}

/// A request saying what a browser on this machine would say.
fn saying(said: &[(&str, &str)]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in said {
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(name.to_lowercase().as_bytes()),
            HeaderValue::from_str(value),
        ) {
            headers.insert(name, value);
        }
    }
    headers
}

/// What a listener from this machine carrying this run's token says.
fn welcome(token: &str) -> Vec<(&str, &str)> {
    vec![(TOKEN_HEADER, token), ("host", "localhost:8471")]
}

/// Say one thing to everyone listening.
async fn say(live: &Live, what: &'static str) -> Option<Event> {
    let said = Rendered::of(EventKind::Log, &what)?;
    Some(live.say(said).await)
}

/// The first thing that comes down an answered stream.
async fn first(answer: Option<Response<Body>>) -> String {
    let Some(answer) = answer else {
        return String::new();
    };
    answer
        .into_body()
        .into_data_stream()
        .next()
        .await
        .and_then(Result::ok)
        .map(|said| String::from_utf8_lossy(&said).into_owned())
        .unwrap_or_default()
}

/// What a response says it is.
fn typed(answer: Option<&Response<Body>>) -> Option<&HeaderValue> {
    answer.and_then(|answer| answer.headers().get(header::CONTENT_TYPE))
}

/// A context reaching nothing: no engine, no stack, no service answering.
///
/// The gather degrades rather than failing, so this produces a whole snapshot
/// with every panel marked — which is the point, since what is under test is
/// that it is *this* gather and not another.
fn nowhere() -> Ctx {
    lemonfiber_testing::a_context()
        .runner(Arc::new(Idle))
        .clock(Stopped::at(0))
        .filesystem(Files::empty())
        .over(lemonfiber_testing::nowhere())
        .build()
        .with_http(Fake::silent())
}

#[test]
fn the_stream_is_where_both_sides_agreed_it_would_be() {
    assert_eq!(PATH, "/api/events");
    assert_eq!(LAST_EVENT_ID, "Last-Event-ID");
}

#[tokio::test]
async fn the_route_is_one_the_surface_can_merge() {
    assert!(Serving::opening().streaming.map(routes).is_some());
}

#[tokio::test]
async fn a_request_carrying_no_token_is_refused_here_as_anywhere() {
    let serving = Serving::opening();

    let answer = serving.answering(&[("host", "localhost:8471")]).await;

    assert_eq!(
        answer.as_ref().map(Response::status),
        Some(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        typed(answer.as_ref()),
        Some(&HeaderValue::from_static("application/json")),
        "a refusal is answered with, not streamed"
    );
}

#[tokio::test]
async fn a_request_naming_another_address_is_refused_here_as_anywhere() {
    let serving = Serving::opening();

    let answer = serving
        .answering(&[
            (TOKEN_HEADER, &serving.token()),
            ("host", "example.com:8471"),
        ])
        .await;

    assert_eq!(
        answer.map(|answer| answer.status()),
        Some(StatusCode::FORBIDDEN)
    );
}

#[tokio::test]
async fn an_admitted_listener_is_answered_with_a_stream_it_can_hold_open() {
    let serving = Serving::opening();

    let answer = serving.answering(&welcome(&serving.token())).await;

    assert_eq!(answer.as_ref().map(Response::status), Some(StatusCode::OK));
    assert_eq!(
        typed(answer.as_ref()),
        Some(&HeaderValue::from_static("text/event-stream"))
    );
    assert_eq!(
        answer
            .as_ref()
            .and_then(|answer| answer.headers().get(header::CACHE_CONTROL)),
        Some(&HeaderValue::from_static("no-store"))
    );
}

#[tokio::test]
async fn a_listener_hears_what_is_said_after_it_arrives() {
    let serving = Serving::opening();
    let answer = serving.answering(&welcome(&serving.token())).await;

    say(&serving.live, "a service restarted").await;

    let heard = first(answer).await;
    assert!(heard.contains("\nevent: log\n"), "{heard}");
    assert!(heard.contains("a service restarted"), "{heard}");
    assert!(heard.starts_with("id: 0-1\n"), "{heard}");
}

#[tokio::test]
async fn a_listener_that_comes_back_is_handed_the_record_it_missed_first() {
    let serving = Serving::opening();
    let seen = say(&serving.live, "before the gap").await;
    say(&serving.live, "during the gap").await;

    let token = serving.token();
    let mut carried = welcome(&token);
    let id = seen.as_ref().map(Event::id).unwrap_or_default();
    carried.push((LAST_EVENT_ID, id));
    let Some(answer) = serving.answering(&carried).await else {
        unreachable!("a welcomed client is answered");
    };
    let mut body = answer.into_body().into_data_stream();
    let mut next = async || {
        body.next()
            .await
            .and_then(Result::ok)
            .map(|said| String::from_utf8_lossy(&said).into_owned())
            .unwrap_or_default()
    };

    let replay = next().await;
    assert!(replay.starts_with("event: replay\n"), "{replay}");
    let heard = next().await;
    assert!(heard.contains("during the gap"), "{heard}");
    assert!(!heard.contains("before the gap"), "{heard}");
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_has_said_nothing_says_so_within_fifteen_seconds() {
    let live = Live::opening(Stopped::at(0));
    let mut listening = live.listening(None).await;

    let began = Instant::now();
    let heard = listening.next().await;

    assert_eq!(heard.as_deref(), Some(BEAT_SAID));
    assert_eq!(
        began.elapsed(),
        BEAT,
        "no later, so a client can trust twice it"
    );
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_has_just_spoken_waits_the_whole_interval_again() {
    let live = Live::opening(Stopped::at(0));
    let mut listening = live.listening(None).await;
    say(&live, "a service restarted").await;

    let spoken = listening.next().await;
    let began = Instant::now();
    let beat = listening.next().await;

    assert!(spoken.is_some_and(|said| said.contains("event: log")));
    assert_eq!(beat.as_deref(), Some(BEAT_SAID));
    assert_eq!(began.elapsed(), BEAT, "a busy stream beats only once quiet");
}

#[tokio::test(start_paused = true)]
async fn a_listener_that_cannot_keep_up_is_ended_rather_than_told_less_than_it_missed() {
    let live = Live::opening(Stopped::at(0));
    let mut listening = live.listening(None).await;
    for _ in 0..FLOOD {
        say(&live, "another one").await;
    }

    assert!(
        listening.next().await.is_none(),
        "it comes back saying where it got to, which the backlog can answer"
    );
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_has_ended_ends_the_listener_with_it() {
    let live = Live::opening(Stopped::at(0));
    let mut listening = live.listening(None).await;
    drop(live);

    assert!(listening.next().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_source_with_nothing_to_say_leaves_the_stream_silent() {
    let live = Live::opening(Stopped::at(0));
    let mut listening = live.listening(None).await;

    live.refresh(&Mute).await;

    assert_eq!(
        listening.next().await.as_deref(),
        Some(BEAT_SAID),
        "a beat, not something nothing gathered"
    );
}

#[tokio::test(start_paused = true)]
async fn the_gather_comes_round_again_on_the_tick() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;
    let gathering =
        tokio::spawn(Arc::clone(&live).gathering(Arc::new(Counting(AtomicUsize::new(0)))));

    let began = Instant::now();
    let first = listening.next().await;
    let straight_away = began.elapsed();
    let again = listening.next().await;
    let round_again = began.elapsed();
    gathering.abort();

    assert!(first.is_some_and(|said| said.contains(r#""data":0"#)));
    assert!(again.is_some_and(|said| said.contains(r#""data":1"#)));
    assert_eq!(straight_away, Duration::ZERO);
    assert_eq!(round_again, TICK);
}

/// Nobody listening is nothing gathered, and the first to arrive is gathered for at once.
///
/// A gather asks every service, the engine and the disks; a server left running
/// with no browser open must not ask them every second for a screen nobody sees.
#[tokio::test(start_paused = true)]
async fn nothing_is_gathered_while_nobody_is_listening() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let counting = Arc::new(Counting(AtomicUsize::new(0)));
    let gathering =
        tokio::spawn(Arc::clone(&live).gathering(Arc::clone(&counting) as Arc<dyn Gathers>));

    tokio::time::sleep(TICK * 30).await;
    assert_eq!(counting.0.load(Ordering::SeqCst), 0, "nobody was listening");

    let began = Instant::now();
    let mut listening = live.listening(None).await;
    let first = listening.next().await;
    assert!(first.is_some_and(|said| said.contains(r#""data":0"#)));
    assert_eq!(began.elapsed(), Duration::ZERO, "gathered for at once");

    drop(listening);
    tokio::time::sleep(TICK * 2).await;
    let after_leaving = counting.0.load(Ordering::SeqCst);
    tokio::time::sleep(TICK * 30).await;
    gathering.abort();
    assert_eq!(
        counting.0.load(Ordering::SeqCst),
        after_leaving,
        "the last listener leaving stops the gathering"
    );
}

#[tokio::test(start_paused = true)]
async fn a_listener_arriving_is_gathered_for_rather_than_made_to_wait() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;
    live.nudge();
    let gathering =
        tokio::spawn(Arc::clone(&live).gathering(Arc::new(Counting(AtomicUsize::new(0)))));

    let began = Instant::now();
    listening.next().await;
    listening.next().await;
    let asked_for = began.elapsed();
    gathering.abort();

    assert_eq!(
        asked_for,
        Duration::ZERO,
        "what it holds is stale until a gather made since replaces it"
    );
}

#[tokio::test]
async fn the_stream_is_fed_by_the_gather_that_answers_the_dashboard() {
    let live = Live::opening(Stopped::at(0));
    let mut listening = live.listening(None).await;
    let dashboard = Dashboard::against(Arc::new(nowhere()));

    live.refresh(&dashboard).await;
    // Twice, because the second gather is handed the first to carry a figure a
    // silent source has stopped giving forward from.
    live.refresh(&dashboard).await;

    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains("\nevent: dashboard\n"), "{heard}");
    assert!(heard.contains(r#""kind":"dashboard""#), "{heard}");
    assert!(heard.contains(r#""telemetry":"#), "{heard}");
    assert!(heard.contains(r#""health":"#), "{heard}");
    assert!(listening.next().await.is_some(), "and the one after it");
}

/// A stack whose household reads is heard with it: the dashboard carries the
/// household's panel ready, and what is newest is said from that same reading.
#[tokio::test]
async fn a_household_that_reads_is_heard_from_the_gather_that_read_it() {
    let live = Live::opening(Stopped::today());
    let mut listening = live.listening(None).await;
    let ctx = lemonfiber_testing::a_context()
        .runner(Arc::new(Idle))
        .build()
        .with_http(Fake::silent());
    let dashboard = Dashboard::against(Arc::new(ctx));

    live.refresh(&dashboard).await;

    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains(r#""household":{"panel":"ready""#), "{heard}");
    let news = listening.next().await.unwrap_or_default();
    assert_eq!(named(&news), Some("news"), "{news}");
}

/// The name an event goes by on the wire, or nothing where it is a beat.
fn named(said: &str) -> Option<&str> {
    said.lines().find_map(|line| line.strip_prefix("event: "))
}

/// What is new is said to a listener when it arrives, and to everyone when it
/// changes, and not on every tick: a phone marks a tab from it, and an unchanged mark
/// is nothing to wake it for. What is playing is said on the same terms, after it.
#[tokio::test]
async fn what_is_new_is_said_to_a_listener_arriving_and_not_on_every_tick() {
    let live = Live::opening(Stopped::at(0));
    let dashboard = Dashboard::against(Arc::new(nowhere()));

    let mut first = live.listening(None).await;
    live.refresh(&dashboard).await;
    live.refresh(&dashboard).await;
    let mut second = live.listening(None).await;
    live.refresh(&dashboard).await;

    let mut heard_first = Vec::new();
    for _ in 0..7 {
        heard_first.push(first.next().await.unwrap_or_default());
    }
    let mut heard_second = Vec::new();
    for _ in 0..3 {
        heard_second.push(second.next().await.unwrap_or_default());
    }

    let names: Vec<Option<&str>> = heard_first.iter().map(|said| named(said)).collect();
    assert_eq!(
        names,
        vec![
            Some("dashboard"),
            Some("news"),
            Some("playing"),
            Some("dashboard"),
            Some("dashboard"),
            Some("news"),
            Some("playing"),
        ]
    );
    let names: Vec<Option<&str>> = heard_second.iter().map(|said| named(said)).collect();
    assert_eq!(
        names,
        vec![Some("dashboard"), Some("news"), Some("playing")]
    );
    assert!(
        heard_second
            .get(1)
            .is_some_and(|said| said.contains(r#""kind":"news""#)
                && said.contains(r#""unread":["requests"]"#)),
        "the newest of each kind by what names them: {heard_second:?}"
    );
}

/// A wait says what it is waiting for, and a browser hears it.
///
/// A browser that asked for a form to be started is answered with a name for the
/// work and then told nothing until the work is over — minutes, on a first start.
/// This is the other end of the seam the command line prints under the command: the
/// core's own words, in the envelope every other event arrives in, under the kind a
/// start's narration already carries.
#[tokio::test]
async fn a_wait_says_what_it_is_waiting_for_to_whoever_is_listening() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;
    let waiting = Saying::onto(Arc::clone(&live));

    waiting
        .say("Still starting: jellyfin, seerr — 45 seconds so far, of 180.")
        .await;

    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains("\nevent: start\n"), "{heard}");
    assert!(
        heard.contains("Still starting: jellyfin, seerr"),
        "the words are the core's, unchanged: {heard}"
    );
    assert!(
        heard.contains("45 seconds so far, of 180."),
        "including how far into the budget it is: {heard}"
    );
}

/// **What is said on the stream every listener shares quotes no line of a service.**
#[tokio::test]
async fn a_line_a_service_wrote_is_not_said_to_every_listener() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;

    Saying::onto(Arc::clone(&live))
        .say(&format!(
            "it did not come up{}a line it wrote",
            lemonfiber_error::QUOTED
        ))
        .await;

    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains("it did not come up"), "{heard}");
    assert!(!heard.contains("a line it wrote"), "{heard}");
}

/// A wait said by work a job names carries the name, and one no job said carries none.
///
/// A client that asked for a start holds the name the accepting reply gave it, and
/// ties each line to that start by it.
#[tokio::test]
async fn a_wait_names_the_job_it_belongs_to_and_an_untied_one_names_none() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;

    Saying::for_job(Arc::clone(&live), "9f2c1a7e04b3d815")
        .say("Still starting: jellyfin — 5 seconds so far, of 180.")
        .await;
    let tied = listening.next().await.unwrap_or_default();
    assert!(tied.contains(r#""job":"9f2c1a7e04b3d815""#), "{tied}");

    Saying::onto(Arc::clone(&live))
        .say("Still starting: jellyfin — 10 seconds so far, of 180.")
        .await;
    let untied = listening.next().await.unwrap_or_default();
    assert!(untied.contains("10 seconds so far"), "{untied}");
    assert!(
        !untied.contains(r#""job""#),
        "a line no job said names none: {untied}"
    );
}

#[tokio::test]
async fn each_line_a_pull_writes_reaches_the_stream_as_a_pull_event_of_its_job() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;

    Saying::for_job(Arc::clone(&live), "9f2c1a7e04b3d815")
        .pulled("jellyfin Pulling")
        .await;

    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains("\nevent: pull\n"), "{heard}");
    assert!(heard.contains("jellyfin Pulling"), "{heard}");
    assert!(heard.contains(r#""job":"9f2c1a7e04b3d815""#), "{heard}");
}

/// A walk's steps carry the name of the job that walks, and the carrying ends with it.
///
/// Its own channel rather than the surface's, so a walk's steps are tied to the walk
/// a client asked for and nothing is left carrying once the walk is over.
#[tokio::test]
async fn a_walks_steps_name_its_job_and_stop_being_carried_when_it_ends() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let (walking, carrying) = Stepping::for_job(Arc::clone(&live), "9f2c1a7e04b3d815");

    walking.said(&Line::searched(3, 12));
    drop(walking);
    carrying.carrying().await;

    let mut listening = live.listening(Some("0-0")).await;
    let replay = listening.next().await.unwrap_or_default();
    assert!(replay.starts_with("event: replay\n"), "{replay}");
    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains("\nevent: step\n"), "{heard}");
    assert!(heard.contains(r#""job":"9f2c1a7e04b3d815""#), "{heard}");
    assert!(
        heard.contains(r#""detail":"3 indexers, 12 releases""#),
        "the step itself is unchanged: {heard}"
    );
}

/// A walk's steps reach whoever is listening, whole rather than written out.
///
/// The words are the core's — what the step is called, and the evidence that makes
/// the line worth reading — and rendering them into a sentence for a browser would
/// be a second copy of the walk's own prose beside the one the terminal draws.
#[tokio::test]
async fn a_walk_says_each_step_to_whoever_is_listening() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let mut listening = live.listening(None).await;
    let (walking, carrying) = Stepping::onto(Arc::clone(&live));
    let saying = tokio::spawn(carrying.carrying());

    walking.said(&Line::searched(5, 47));

    let heard = listening.next().await.unwrap_or_default();
    saying.abort();
    assert!(heard.contains("\nevent: step\n"), "{heard}");
    assert!(
        heard.contains(r#""step":"searching""#),
        "the step itself, for a browser to draw: {heard}"
    );
    assert!(
        heard.contains(r#""detail":"5 indexers, 47 releases""#),
        "and the evidence, in the core's own words: {heard}"
    );
}

/// A step said with nobody to carry it goes nowhere, rather than failing the walk.
///
/// A run whose surface has gone away is a run that goes on running; a walk made to
/// fail because nobody was listening would be a walk made worse by the reporting
/// added to it.
#[tokio::test]
async fn a_step_said_after_the_surface_has_gone_is_not_a_walk_that_failed() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let (walking, carrying) = Stepping::onto(Arc::clone(&live));
    drop(carrying);

    walking.said(&Line::searched(1, 1));

    let mut listening = live.listening(None).await;
    assert_eq!(
        listening.next().await.as_deref(),
        Some(BEAT_SAID),
        "nothing was said, and the stream is still there to say so"
    );
}

/// Carrying ends when the last narrator is let go, which is when the run ends.
///
/// Started once with the surface rather than once per walk, so a walk that finished
/// must leave it open for the next one — and only the surface going away closes it.
#[tokio::test]
async fn carrying_the_steps_ends_when_there_is_nothing_left_to_say_them() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let (walking, carrying) = Stepping::onto(Arc::clone(&live));

    walking.said(&Line::searched(2, 9));
    drop(walking);
    carrying.carrying().await;

    let mut listening = live.listening(Some("0-0")).await;
    let replay = listening.next().await.unwrap_or_default();
    assert!(replay.starts_with("event: replay\n"), "{replay}");
    let heard = listening.next().await.unwrap_or_default();
    assert!(heard.contains("\nevent: step\n"), "{heard}");
    assert!(
        heard.contains(r#""detail":"2 indexers, 9 releases""#),
        "{heard}"
    );
}

/// An envelope that will not render is not said, rather than said as something else.
#[tokio::test]
async fn nothing_rendered_is_nothing_said() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    live.say_if_rendered(None).await;

    let mut listening = live.listening(None).await;
    assert_eq!(
        listening.next().await.as_deref(),
        Some(BEAT_SAID),
        "the stream is still there, and has said nothing"
    );
}

/// A client that comes back is handed the newest line a wait said while it was away,
/// once, and not the lines that line replaced.
#[tokio::test(start_paused = true)]
async fn a_client_that_comes_back_is_handed_the_newest_line_of_a_wait() {
    let live = Arc::new(Live::opening(Stopped::at(0)));
    let seen = say(&live, "one line it did read").await;
    let waiting = Saying::onto(Arc::clone(&live));
    waiting
        .say("Still starting: jellyfin — 5 seconds so far, of 180.")
        .await;
    waiting
        .say("Still starting: jellyfin — 10 seconds so far, of 180.")
        .await;

    let mut arriving = live.listening(seen.as_ref().map(Event::id)).await;

    let replay = arriving.next().await.unwrap_or_default();
    assert!(replay.starts_with("event: replay\n"), "{replay}");
    let handed = arriving.next().await.unwrap_or_default();
    assert!(handed.contains("event: start"), "{handed}");
    assert!(handed.contains("10 seconds so far"), "{handed}");
    assert_eq!(
        arriving.next().await.as_deref(),
        Some(BEAT_SAID),
        "the line it replaced is not handed back as well"
    );
}

/// A session voided while its stream is open ends the stream at the first thing said
/// once the last yes has run out, rather than carrying on until the client next asks
/// for something — and a busy stream is not asked before every single thing it says.
///
/// Removing the kept password is what voids an operator's session, and it is the
/// same check every other request meets.
#[tokio::test(start_paused = true)]
async fn a_stream_whose_session_is_voided_ends_once_its_last_yes_runs_out() {
    let named = "listener-session-voided";
    let kept = crate::door::keeping(named);
    let mut reading = crate::idle::ctx();
    reading.settings.admission = Some(kept.to_path_buf());
    let clock = Stopped::at(0);
    reading.seams.clock = clock.clone();
    let Some(credential) = lemonfiber_core::admission::Credential::at(&kept) else {
        unreachable!("the password was just kept");
    };
    let Some(admitted) = reading
        .admitting
        .sessions
        .opened(
            &crate::door::not_the_token(),
            clock.now(),
            lemonfiber_core::app::admitting::Opened::Operator(credential),
        )
        .await
    else {
        unreachable!("a cycling source always mints a session");
    };
    let Some(token) = Token::mint(&given()) else {
        unreachable!("a cycling source always mints one");
    };
    let live = Arc::new(Live::opening(clock));
    let streaming = Arc::new(Streaming {
        token: Arc::new(token),
        bound: lemonfiber_api::guard::Binding::here(8471),
        live: Arc::clone(&live),
        reading: Arc::new(reading),
    });
    let answer = stream(State(streaming), None, saying(&welcome(&admitted.token))).await;
    assert_eq!(answer.status(), StatusCode::OK);
    let mut body = answer.into_body().into_data_stream();

    say(&live, "while it stood").await;
    let heard = body.next().await.and_then(Result::ok);
    let _ = std::fs::remove_file(&kept);
    say(&live, "just after it went").await;
    let soon = body.next().await.and_then(Result::ok);
    tokio::time::advance(lemonfiber_api::events::RECHECKED_EVERY).await;
    say(&live, "after it went").await;
    let after = body.next().await;

    assert!(heard.is_some_and(|said| String::from_utf8_lossy(&said).contains("while it stood")));
    assert!(
        soon.is_some_and(|said| String::from_utf8_lossy(&said).contains("just after it went")),
        "the stream asked again before every thing it said"
    );
    assert!(after.is_none(), "a voided session was still told things");
}
