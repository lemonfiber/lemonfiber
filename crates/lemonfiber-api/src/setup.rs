//! First-run setup, one request at a time.
//!
//! A terminal holds the whole conversation on its stack; a browser cannot, so the
//! walk is taken a request at a time. Each one names a step of it — where am I,
//! here is one answer, back one, apply, and the way out of an apply that stopped
//! part-way — and each becomes one of the core's own commands, so what a browser
//! can do to a fresh machine is what the command line can do to it and nothing
//! more.
//!
//! **A credential is proven where it is entered.** An indexer key and a Usenet
//! login are tested against their live services as the answer is given, and what
//! the service said comes back on the report — so a browser shows the test happen
//! rather than a silent pass, exactly as a terminal run does. What is recorded is
//! what the test established, never what the caller asserted.
//!
//! Nothing is held between requests here. The answers gathered so far live in the
//! resumable progress file setup already writes, which is what a terminal run
//! reads too: a setup begun in a browser is one a terminal finishes, two windows
//! open on it are looking at one run, and reloading the page loses nothing.
//!
//! Its own endpoints rather than named actions, because the actions surface takes
//! one flat carrier of arguments and an answer is not one — it is the question it
//! belongs to, tagged, and a flat carrier would let one arrive answering two.
//!
//! **What comes back never repeats what was entered.** Setup gathers an indexer
//! key and a provider password, and a machine-readable answer is one a caller can
//! log; the report says what was decided and withholds every value nobody has
//! written down a reason for showing, exactly as `config show` does.

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lemonfiber_core::app::{dispatch, Command, SetupAction};
use lemonfiber_core::model::kind::{Kind, JOB};
use lemonfiber_core::wizard::{Answer, Choice, Vpn};
use serde::Deserialize;

use crate::actions::{said_by, unnameable};
use crate::admission::Caller;
use crate::entitled::{may, Door};
use crate::jobs::{accepted, Job};
use crate::read::{enveloped, refusing};
use crate::refusal::Refusal;
use crate::router::Serving;
use crate::routing::{Serves, Taking};

/// Where one answer to a question setup asks is given.
pub const ANSWER: &str = "/api/setup/answer";

/// Where the way out of an interrupted apply is chosen.
pub const RECOVER: &str = "/api/setup/recover";

/// The work an answer that outlives its request is started as.
const SETUP: &str = "setup";

/// The six requests setup is walked with.
///
/// Each answers with where the walk left setup, as the command it reaches does; an answer
/// giving a VPN login answers with the name of the work that tries it.
#[must_use]
pub fn routes() -> Serves<Serving> {
    let answering = |action| Command::Setup(action).answered_under();
    let walked = answering(SetupAction::Next);
    let given: Vec<Kind> = walked.iter().copied().chain([JOB]).collect();
    Serves::new()
        .get("/api/setup", standing, answering(SetupAction::Where))
        .post(ANSWER, answered, Taking::Body, &given)
        .post("/api/setup/next", onward, Taking::Nothing, walked)
        .post("/api/setup/back", backward, Taking::Nothing, walked)
        .post("/api/setup/apply", applied, Taking::Nothing, walked)
        .post(RECOVER, recovered, Taking::Body, walked)
}

/// Where setup stands, and what it is still asking for.
async fn standing(State(serving): State<Serving>, caller: Caller) -> Response {
    walked(&serving, &caller, SetupAction::Where).await
}

/// One question answered.
async fn answered(
    State(serving): State<Serving>,
    caller: Caller,
    given: Result<Json<Answer>, JsonRejection>,
) -> Response {
    let Ok(Json(answer)) = given else {
        return Refusal::NotAnAnswer.answered();
    };
    if signs_in(&answer) {
        return tried(&serving, &caller, answer).await;
    }
    walked(&serving, &caller, SetupAction::Answer(answer)).await
}

/// Whether `answer` gives a VPN login, which is tried before it is kept: that downloads what it
/// is tried in and waits for a tunnel to open, so it outlives the request.
fn signs_in(answer: &Answer) -> bool {
    matches!(answer, Answer::Vpn(Vpn::Carrying(given)) if !given.secrets.is_empty())
}

/// `answer` carried out as a job, answered with the name its outcome is asked for by.
async fn tried(serving: &Serving, caller: &Caller, answer: Answer) -> Response {
    let command = Command::Setup(SetupAction::Answer(answer));
    let command = match may(caller, Door::Acting, command).granted() {
        Ok(command) => command,
        Err(refused) => return *refused,
    };
    let Some(job) = Job::mint(serving.own.random.as_ref()) else {
        return unnameable();
    };
    let ctx = said_by(serving, &serving.ctx, &job);
    serving.jobs.start(&job, SETUP, command, ctx, caller).await;
    accepted(&job, SETUP)
}

/// On to the next step, for the steps that only inform.
async fn onward(State(serving): State<Serving>, caller: Caller) -> Response {
    walked(&serving, &caller, SetupAction::Next).await
}

/// Back to the previous question.
async fn backward(State(serving): State<Serving>, caller: Caller) -> Response {
    walked(&serving, &caller, SetupAction::Back).await
}

/// The reviewed answers written.
///
/// Answered with its outcome rather than with a name to follow, because applying
/// reads and writes lemonfiber's own files and reaches neither the container
/// engine nor a service — it has finished by the time a reply could be written.
async fn applied(State(serving): State<Serving>, caller: Caller) -> Response {
    walked(&serving, &caller, SetupAction::Apply).await
}

/// One way out of an apply that stopped part-way.
///
/// The choice is the whole body, because it is the whole of what a caller decides:
/// what was already written is on the report they read before choosing, and naming
/// it back would be asking them to repeat what they were just told.
///
/// Answered with its outcome rather than with a name to follow, for the reason
/// applying is: a recovery reverses settings and directories and re-applies the
/// answers, all of which are lemonfiber's own files.
async fn recovered(
    State(serving): State<Serving>,
    caller: Caller,
    given: Result<Json<Chosen>, JsonRejection>,
) -> Response {
    let Ok(Json(chosen)) = given else {
        return Refusal::NotAnAnswer.answered();
    };
    walked(&serving, &caller, SetupAction::Recover(chosen.choice)).await
}

/// The way out of an interrupted apply a caller picked.
///
/// A named field rather than a bare word, so the body is an object like every other
/// this surface takes and a second thing to decide can be added without the shape
/// changing under a caller.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "SetupRecovery")]
struct Chosen {
    /// Which of the three ways out.
    choice: Choice,
}

/// The bodies setup's routes take, each with the route it is sent to, described from
/// the types the routes read them into.
pub(crate) fn bodies() -> [(&'static str, schemars::Schema); 2] {
    [
        (ANSWER, schemars::schema_for!(Answer)),
        (RECOVER, schemars::schema_for!(Chosen)),
    ]
}

/// One step of the walk, carried out and answered with where it left setup.
async fn walked(serving: &Serving, caller: &Caller, action: SetupAction) -> Response {
    let command = match may(caller, Door::Acting, Command::Setup(action)).granted() {
        Ok(command) => command,
        Err(refused) => return *refused,
    };
    match dispatch(command, &serving.ctx).await {
        Ok(outcome) => enveloped(StatusCode::OK, outcome.envelope().to_json()),
        Err(problem) => crate::spoken::refused(refusing(&problem), *problem),
    }
}
