use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::proving::Proving;
use tokio::time::Instant;

use super::super::{FETCHING, WAITS};
use super::{Fetching, GivenUp, one_off};
use crate::error::Problem;
use crate::error::codes::life::PULL_THROTTLED;
use crate::error::codes::stack::FENCE_UNHELD;
use crate::ports::program::{Joined, Ran, Run, Unran};

/// An image pinned by its digest and named by its tag too, as the bundle pins the fence's.
const PINNED: &str = "ghcr.io/lemonfiber/fence:0.19.0@sha256:9e1d000000000000000000000000000000000000000000000000000000000000";

/// The same image named by its tag alone.
const TAGGED: &str = "ghcr.io/lemonfiber/fence:0.19.0";

/// What the engine said fetching the fence's image for a start, as a run of the status watch
/// recorded it.
const CUT_OFF: &str = "Docker stream error: failed to copy: httpReadSeeker: failed open: failed to do request: Get \"https://ghcr.io/v2/lemonfiber/fence/blobs/sha256:9e1d\": EOF";

/// The failed request for the image's manifest, which names no layer.
const UNREACHED: &str = "failed to do request: Head \"https://ghcr.io/v2/lemonfiber/fence/manifests/sha256:9e1d\": net/http: TLS handshake timeout";

/// What the engine says where its own disk is full.
const FULL: &str =
    "failed to copy: write /var/lib/docker/tmp/GetImageBlob1: no space left on device";

/// What the engine says of a registry's rate limit.
const LIMITED: &str = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";

/// A run of `image`.
fn run(image: &str) -> Run {
    Run {
        image: image.to_owned(),
        args: Vec::new(),
        env: Vec::new(),
        user: None,
        security_opt: Vec::new(),
        cap_drop: Vec::new(),
        cap_add: Vec::new(),
        pids_limit: 1,
        read_only: true,
        memory: None,
        bound: None,
        within: Duration::from_secs(1),
        read_at_most: 1024,
        network: Joined::Nothing,
        pull: true,
    }
}

/// The engine could not fetch the image, saying `reason`.
fn unfetched(reason: &str) -> Result<Ran, Unran> {
    Err(Unran::Unfetched {
        reason: reason.to_owned(),
    })
}

/// An engine failing to fetch the image over each of `reasons` in turn, then holding it.
fn failing(reasons: &[&str]) -> Arc<Proving> {
    Proving::beginning(
        reasons.iter().map(|reason| unfetched(reason)).collect(),
        Vec::new(),
        Proving::exited(0, "held\n"),
    )
}

/// One act making one-off runs: what it was told, and the images it gave up.
#[derive(Default)]
struct Act {
    heard: Heard,
    given_up: GivenUp,
}

impl Act {
    /// What `program` came to running `image`.
    async fn ran(&self, program: &Proving, image: &str) -> Result<Ran, Unran> {
        let fetching = Fetching {
            narrator: &self.heard,
            given_up: &self.given_up,
        };
        one_off(program, Some(fetching), &run(image)).await
    }

    /// The code and summary beneath a refusal over a run it could not make.
    fn beneath(&self) -> Option<(crate::error::Code, String)> {
        self.given_up
            .beneath(Problem::declared(FENCE_UNHELD, String::new()))
            .cause
            .map(|cause| (cause.code, cause.summary))
    }
}

#[tokio::test(start_paused = true)]
async fn an_image_whose_download_was_cut_off_is_fetched_on_the_second_try() {
    for reason in [CUT_OFF, UNREACHED] {
        let program = failing(&[reason]);
        let act = Act::default();
        let started = Instant::now();

        let came = act.ran(&program, PINNED).await;

        assert_eq!(came, Proving::exited(0, "held\n"), "{reason}");
        assert_eq!(program.asked().len(), 2, "{reason}");
        assert_eq!(started.elapsed(), FETCHING[0]);
        assert_eq!(
            act.heard.said(),
            [
                "lemonfiber could not fetch an image pinned by its digest, so it waits 10 s and tries again (2 of 4)"
            ]
        );
        assert_eq!(act.beneath(), None);
    }
}

#[tokio::test(start_paused = true)]
async fn an_image_no_try_fetches_is_refused_in_the_engines_words_and_waited_for_once() {
    let program = failing(&[CUT_OFF; 5]);
    let act = Act::default();
    let started = Instant::now();

    let came = act.ran(&program, PINNED).await;

    assert_eq!(came, unfetched(CUT_OFF));
    assert_eq!(
        came.err().map(|unran| unran.to_string()),
        Some(format!("the container engine refused the run: {CUT_OFF}"))
    );
    assert_eq!(program.asked().len(), 4, "the first try and three more");
    assert_eq!(started.elapsed(), FETCHING.iter().sum::<Duration>());
    assert_eq!(act.beneath(), None);
    assert_eq!(
        act.heard.said().last().map(String::as_str),
        Some("lemonfiber tried 4 times to fetch an image pinned by its digest")
    );

    assert_eq!(act.ran(&program, PINNED).await, unfetched(CUT_OFF));
    assert_eq!(program.asked().len(), 5, "asked once more in the same act");
    assert_eq!(act.heard.said().len(), 4, "three waits, and how often");
    assert_eq!(started.elapsed(), FETCHING.iter().sum::<Duration>());
    assert!(act.ran(&program, PINNED).await.is_ok(), "and answered");
}

#[tokio::test(start_paused = true)]
async fn an_image_given_up_is_waited_for_again_in_another_act_and_another_image_in_the_same() {
    let given_up = Act::default();
    let _ = given_up.ran(&failing(&[CUT_OFF; 4]), PINNED).await;
    let other = PINNED.replace("fence", "other");

    for (act, image) in [(&given_up, other.as_str()), (&Act::default(), PINNED)] {
        let program = failing(&[CUT_OFF]);

        assert!(act.ran(&program, image).await.is_ok(), "{image}");
        assert_eq!(program.asked().len(), 2, "{image}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_run_is_made_once_where_another_would_change_nothing() {
    for (image, answer) in [
        (PINNED, unfetched(FULL)),
        (TAGGED, unfetched(CUT_OFF)),
        (TAGGED, unfetched(UNREACHED)),
        (
            PINNED,
            Err(Unran::Refused {
                reason: CUT_OFF.to_owned(),
            }),
        ),
        (PINNED, Proving::exited(1, CUT_OFF)),
    ] {
        let program = Proving::answering(answer.clone());
        let act = Act::default();

        assert_eq!(act.ran(&program, image).await, answer);
        assert_eq!(program.asked().len(), 1, "{image}: {answer:?}");
        assert!(act.heard.said().is_empty(), "{image}: {answer:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_run_that_may_fetch_nothing_is_made_once_and_waits_for_nothing() {
    let program = failing(&[CUT_OFF]);
    let started = Instant::now();

    let came = one_off(program.as_ref(), None, &run(PINNED)).await;

    assert_eq!(came, unfetched(CUT_OFF));
    assert_eq!(program.asked().len(), 1);
    assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_registry_refusing_every_try_for_its_rate_limit_is_said_beneath_the_refusal() {
    let program = failing(&[LIMITED; 5]);
    let act = Act::default();
    let started = Instant::now();
    let refused = |times: &str| {
        Some((
            PULL_THROTTLED,
            format!(
                "A registry refused an image for its rate limit {times}, so nothing more was started"
            ),
        ))
    };

    assert_eq!(act.ran(&program, PINNED).await, unfetched(LIMITED));
    assert_eq!(program.asked().len(), 4);
    assert_eq!(started.elapsed(), WAITS.iter().sum::<Duration>());
    assert_eq!(act.beneath(), refused("4 times"));

    assert_eq!(act.ran(&program, PINNED).await, unfetched(LIMITED));
    assert_eq!(program.asked().len(), 5);
    assert_eq!(started.elapsed(), WAITS.iter().sum::<Duration>());
    assert_eq!(act.beneath(), refused("5 times"));

    let late = Act::default();
    let program = failing(&[CUT_OFF, CUT_OFF, CUT_OFF, CUT_OFF, LIMITED]);
    let _ = late.ran(&program, PINNED).await;
    let _ = late.ran(&program, PINNED).await;
    assert_eq!(late.beneath(), refused("once"));
}
