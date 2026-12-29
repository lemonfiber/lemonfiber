//! A reset for a lost device: everybody is signed out of the request service, which can end
//! no one person's sessions, once that is agreed to and never without starting it again.

use std::path::Path;
use std::sync::Arc;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{dispatch, Command, Outcome, Reissuing};
use lemonfiber_core::config::Settings;
use lemonfiber_core::model::{Invitation, ResetSignedOut, SignedOutHow, SignedOutOf};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::http::Request;
use lemonfiber_core::ports::process::Output;
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{Recording, Reporting};
use lemonfiber_testing::requests::{self, REQUESTS};
use lemonfiber_testing::{media, Holds as _};

/// The request service itself, which its adapter fronts.
const SERVICE: &str = "seerr";

/// What one reset said, and everything it did.
struct Ran {
    /// The invitation handed back.
    invitation: Option<Invitation>,
    /// Everything it asked.
    sent: Vec<Request>,
    /// Every command it had the engine run.
    commands: Vec<Vec<String>>,
}

impl Ran {
    /// What it said of the request service.
    fn requests(&self) -> Option<&ResetSignedOut> {
        let entry = &self.invitation.as_ref()?.entry;
        entry
            .signed_out
            .iter()
            .find(|one| one.place == SignedOutOf::RequestService)
    }

    /// Where the first command holding `word` stands among those run, where one does.
    fn at(&self, word: &str) -> Option<usize> {
        self.commands
            .iter()
            .position(|argv| argv.iter().any(|said| said == word))
    }

    /// Whether the request service was asked to end every session.
    fn ended(&self) -> bool {
        self.sent
            .iter()
            .any(|asked| asked.url.contains(requests::intake("end_sessions")))
    }
}

/// Reset ana with a device of hers lost, agreed to where `confirm`, where the request service
/// stands as `lifecycle` and answers `ending` when it is asked to end every session.
async fn resetting(tag: &str, confirm: bool, lifecycle: Lifecycle, ending: Answer) -> Ran {
    let env = recorded_admin(tag);
    let stack = crate::common::household::stack_beside(&env);
    let mut routes = vec![(requests::intake("end_sessions"), vec![ending])];
    routes.extend(media::household(
        &[media::member("9", "ana", true)],
        &media::member("9", "ana", true),
        &[],
    ));
    let http = Fake::by_path_in_turn(routes);
    let runner = Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })));
    let service = Reporting::holding(&[SERVICE], lifecycle, Health::Healthy);
    let engine = media::running_to_invite()
        .alongside(REQUESTS.running())
        .alongside(service);
    let ctx = REQUESTS.keyed_in(
        media::inviting_in(
            lemonfiber_testing::a_context()
                .engine(Arc::new(engine))
                .runner(runner.clone())
                .over(Source::External(stack.leaked()))
                .settings(Settings {
                    env_file: Some(env.to_path_buf()),
                    household_host: Some("192.168.1.20".to_owned()),
                    ..Settings::default()
                })
                .build()
                .with_http(http.clone()),
        )
        .holding(stack),
    );
    let said = dispatch(
        Command::Reissue(Reissuing {
            lost: true,
            confirm,
            ..Reissuing::at_the_terminal("ana".to_owned())
        }),
        &ctx,
    )
    .await;
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));
    Ran {
        invitation: match said {
            Ok(Outcome::Invitation(invitation)) => Some(invitation),
            _ => None,
        },
        sent: http.requests(),
        commands: runner.seen(),
    }
}

/// Until it is agreed to, what it costs everybody is said and nothing is done.
#[tokio::test]
async fn what_it_costs_everybody_is_said_before_anything_is_done() {
    let ran = resetting("lost-asked", false, Lifecycle::Running, media::taken()).await;

    assert!(ran.invitation.as_ref().is_some_and(|one| one.rehearsed));
    assert!(ran.requests().is_some_and(|one| one
        .said
        .contains("everybody in the household signs in there again")));
    assert!(media::asked(&ran.sent, "reset").is_empty() && !ran.ended());
    assert_eq!(ran.at("stop"), None);
}

/// Agreed to, the service is stopped, told to end every session and started again, in that
/// order, after the person's own password is replaced.
#[tokio::test]
async fn everybody_is_signed_out_while_the_service_stands_stopped() {
    let ran = resetting("lost-agreed", true, Lifecycle::Running, media::taken()).await;

    assert_eq!(media::asked(&ran.sent, "reset").len(), 1);
    assert!(ran.ended());
    let (stopped, started) = (ran.at("stop"), ran.at("up"));
    assert!(stopped.is_some() && stopped < started, "{:?}", ran.commands);
    assert_eq!(
        ran.requests().map(|one| one.how),
        Some(SignedOutHow::SignedOut)
    );
}

/// A service that would not end them is started again all the same, and a lost device is said
/// to be signed in there still.
#[tokio::test]
async fn a_service_that_ends_nothing_is_started_again_all_the_same() {
    let ran = resetting("lost-refused", true, Lifecycle::Running, media::refusing()).await;

    assert!(ran.at("stop").is_some() && ran.at("stop") < ran.at("up"));
    assert_eq!(
        ran.requests().map(|one| one.how),
        Some(SignedOutHow::StillSignedIn)
    );
}

/// A service the operator stopped is told to end them and left stopped, so whether it did is
/// known only once it runs.
#[tokio::test]
async fn a_service_the_operator_stopped_is_left_stopped() {
    let ran = resetting("lost-stopped", true, Lifecycle::Exited, media::taken()).await;

    assert!(ran.ended());
    assert_eq!((ran.at("stop"), ran.at("up")), (None, None));
    assert_eq!(
        ran.requests().map(|one| one.how),
        Some(SignedOutHow::NotKnown)
    );
}
