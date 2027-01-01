use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::{AGAIN, Clients, GO_AHEAD, SILENT_FOR, Ways, drained};
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::Problem;
use crate::error::codes::life::CLIENT_SILENT;
use crate::ports::Narrator;
use crate::ports::docker::{Engine, Health, Lifecycle};
use crate::ports::http::Http;
use crate::test_support::{a_context, env_without_password, torrent};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{Reporting, Switched};

/// How many looks a client silent for `long` misses, one every [`AGAIN`].
fn looks(long: Duration) -> usize {
    usize::try_from(long.as_secs() / AGAIN.as_secs()).unwrap_or_default()
}

/// What waiting for the torrent client of somebody else's plugin comes to, where it gives
/// `answers` in turn and `engine` changes what the engine says, with how long it took and
/// what was said.
async fn waited(
    tag: &str,
    answers: Vec<Answer>,
    engine: impl FnOnce(Arc<dyn Engine>) -> Arc<dyn Engine>,
    ways: &Ways,
) -> (Result<(), Box<Problem>>, Duration, Vec<String>) {
    let env = env_without_password(tag);
    let heard = Arc::new(Heard::default());
    let (at, _) = torrent::transfers(&[]);
    let settings = Settings {
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    let mut ctx: Ctx = torrent::reaching_theirs(
        a_context()
            .settings(settings)
            .build()
            .with_patience(Duration::ZERO)
            .with_http(Fake::by_path_in_turn(vec![(at, answers)]) as Arc<dyn Http>)
            .with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>),
        &["dl"],
    );
    ctx.seams.engine = engine(Arc::clone(&ctx.seams.engine));
    let began = Instant::now();
    let client = [torrent::THEIR_CLIENT.to_owned()];
    let clients = Clients::StoppedWith {
        forms: &[],
        services: &client,
    };
    let came = drained(&ctx, clients, ways).await;
    (came, began.elapsed(), heard.said())
}

/// An answer that never comes.
fn silence() -> Answer {
    Answer::unreached("nothing answered")
}

/// A client silent for the whole bound ends the wait, named with both ways out, and is said
/// once to be waited for.
#[tokio::test(start_paused = true)]
async fn a_client_silent_for_the_whole_bound_ends_the_wait() {
    let ways = Ways {
        wait: Some("lemonfiber wait"),
        ahead: Some("lemonfiber ahead"),
    };
    for (ways, details) in [
        (&ways, ["lemonfiber wait", "lemonfiber ahead"].map(Some)),
        (&GO_AHEAD, [None, None]),
    ] {
        let (came, took, said) = waited("wait-silent", vec![silence()], |held| held, ways).await;

        let refused = came.err();
        assert_eq!(
            refused.as_ref().map(|why| why.code),
            Some(CLIENT_SILENT),
            "{refused:?}"
        );
        let refused = refused.map(|why| {
            let ways: Vec<Option<String>> =
                why.remedies.iter().map(|one| one.detail.clone()).collect();
            (why.summary.contains(torrent::THEIR_CLIENT), ways)
        });
        assert_eq!(
            refused,
            Some((true, details.map(|one| one.map(str::to_owned)).to_vec()))
        );
        assert!(
            took >= SILENT_FOR && took < SILENT_FOR + AGAIN * 2,
            "{took:?}"
        );
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said.concat().contains(torrent::THEIR_CLIENT), "{said:?}");
    }
}

/// A client that refuses for the whole bound ends the wait too, and is not said to have been
/// silent.
#[tokio::test(start_paused = true)]
async fn a_client_refusing_for_the_whole_bound_is_not_said_to_be_silent() {
    let answers = vec![torrent::refusing()];
    let (came, took, _) = waited("wait-refused", answers, |held| held, &GO_AHEAD).await;

    let refused = came.err();
    assert_eq!(refused.as_ref().map(|why| why.code), Some(CLIENT_SILENT));
    let meaning = refused.map(|why| why.meaning).unwrap_or_default();
    assert!(
        meaning.contains("answered without saying what it is downloading"),
        "{meaning}"
    );
    assert!(!meaning.contains("did not answer"), "{meaning}");
    assert!(took >= SILENT_FOR, "{took:?}");
}

/// A client that answers again before the bound is waited for from the start again, so one
/// silent for longer than the bound in all is not given up on.
#[tokio::test(start_paused = true)]
async fn a_client_that_answers_again_is_waited_for_anew() {
    let four = looks(Duration::from_secs(4 * 60));
    let (_, coming) = torrent::transfers(&[torrent::carrying()]);
    let (_, finished) = torrent::transfers(&[torrent::finished()]);
    let mut answers = vec![silence(); four];
    answers.push(coming);
    answers.extend(vec![silence(); four]);
    answers.push(finished);

    let (came, took, said) = waited("wait-again", answers, |held| held, &GO_AHEAD).await;

    assert!(came.is_ok(), "{came:?}");
    assert!(took > SILENT_FOR, "{took:?}");
    assert_eq!(
        said.last().map(String::as_str),
        Some("downloads finished — stopping now"),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|line| line.contains("1 download to finish")),
        "{said:?}"
    );
}

/// A client that stops running while it is waited for has nothing left to wait for.
#[tokio::test(start_paused = true)]
async fn a_client_that_stops_running_is_waited_for_no_longer() {
    let stopping = Duration::from_secs(60);
    let began = Instant::now();
    let (came, took, _) = waited(
        "wait-stopped",
        vec![silence()],
        |before| {
            Arc::new(Switched {
                before,
                after: Arc::new(Reporting::holding(
                    &[torrent::THEIR_CLIENT],
                    Lifecycle::Exited,
                    Health::Healthy,
                )),
                switched: Box::new(move || began.elapsed() >= stopping),
            })
        },
        &GO_AHEAD,
    )
    .await;

    assert!(came.is_ok(), "{came:?}");
    assert!(took >= stopping && took < SILENT_FOR, "{took:?}");
}
