//! A reset for a lost device: everybody is signed out of the request service, which can end
//! no one person's sessions, once that is agreed to and never without starting it again.

use std::sync::Arc;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Reissuing};
use lemonfiber_core::config::Settings;
use lemonfiber_core::error::Problem;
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

/// A household of ana alone, whose request service stands as `lifecycle`.
struct Home {
    /// Where its settings are kept.
    env: lemonfiber_fixtures::scratch::Scratch,
    /// What it runs in.
    ctx: Ctx,
    /// Everything it asks.
    http: Arc<Fake>,
    /// Every command it has the engine run.
    runner: Arc<Recording>,
}

impl Home {
    /// The household under `tag`, answering `first` before what every other operation answers.
    fn new(tag: &str, lifecycle: Lifecycle, first: Vec<(&'static str, Vec<Answer>)>) -> Self {
        let env = recorded_admin(tag);
        let stack = crate::common::household::stack_beside(&env);
        let mut routes = first;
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
        Self {
            env,
            ctx,
            http,
            runner,
        }
    }

    /// Reset ana, with a device of hers `lost` and agreed to where `confirm`.
    async fn reset(&self, lost: bool, confirm: bool) -> Result<Invitation, Box<Problem>> {
        dispatch(
            Command::Reissue(Reissuing {
                lost,
                confirm,
                ..Reissuing::at_the_terminal("ana".to_owned())
            }),
            &self.ctx,
        )
        .await
        .map(|outcome| match outcome {
            Outcome::Invitation(invitation) => invitation,
            other => unreachable!("a member's reset answers with an invitation, not {other:?}"),
        })
    }

    /// The accounts `operation` was asked about so far.
    fn asked(&self, operation: &str) -> Vec<String> {
        media::asked_about(&self.http.requests(), operation)
    }

    /// Whether the record of offers names ana's account.
    fn offered(&self) -> bool {
        std::fs::read_to_string(self.env.with_file_name("invitations.json"))
            .ok()
            .and_then(|held| serde_json::from_str::<serde_json::Value>(&held).ok())
            .is_some_and(|held| held["offers"].get("9").is_some())
    }

    /// Put an offer out for ana's account, made an hour ago.
    fn offering(&self) {
        let at = |hours: i64| {
            jiff::Timestamp::now()
                .checked_add(jiff::SignedDuration::from_hours(hours))
                .map(|moment| moment.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
                .unwrap_or_default()
        };
        let offers = serde_json::json!({"9": {
            "offered": at(-1),
            "lapses": at(47),
            "claim": TokenHash::of("before").as_str(),
            "sealed": "sealed",
        }});
        let written = std::fs::write(
            self.env.with_file_name("invitations.json"),
            media::on_offer(&offers),
        );
        assert!(written.is_ok(), "{written:?}");
    }
}

/// Reset ana with a device of hers lost, agreed to where `confirm`, where the request service
/// stands as `lifecycle` and answers `ending` when it is asked to end every session.
async fn resetting(tag: &str, confirm: bool, lifecycle: Lifecycle, ending: Answer) -> Ran {
    let home = Home::new(
        tag,
        lifecycle,
        vec![(requests::intake("end_sessions"), vec![ending])],
    );
    let invitation = home.reset(true, confirm).await.ok();
    Ran {
        invitation,
        sent: home.http.requests(),
        commands: home.runner.seen(),
    }
}

/// The code `refused` carries and every command its remedies name.
fn told(refused: Result<Invitation, Box<Problem>>) -> (String, Vec<String>) {
    let Err(problem) = refused else {
        return (String::new(), Vec::new());
    };
    let named = problem.remedies.into_iter().filter_map(|one| one.detail);
    (problem.code.as_str().to_owned(), named.collect())
}

/// The command that starts the service invitations are answered by.
const STARTS_IT: &str = "lemonfiber up --service decline";

/// The command that keeps a lost device out and finishes the reset.
const FINISHES_IT: &str = "lemonfiber reissue ana --lost --confirm";

/// The service invitations are answered by is down while a phone is lost: the account is
/// switched off at once and stays so, its old offer goes, and the same command finishes the
/// reset once the service is back.
#[tokio::test]
async fn a_lost_phone_is_kept_out_while_nothing_answers_invitations() {
    let home = Home::new(
        "lost-down",
        Lifecycle::Running,
        vec![
            (
                media::declining("page"),
                vec![Answer::Silent, media::answered(&"/invitation/{token}")],
            ),
            (requests::intake("end_sessions"), vec![media::taken()]),
        ],
    );
    home.offering();

    let first = told(home.reset(true, true).await);

    assert_eq!(
        first,
        (
            "REISSUE-7".to_owned(),
            vec![STARTS_IT.to_owned(), FINISHES_IT.to_owned()]
        )
    );
    assert_eq!(home.asked("suspend"), ["9"]);
    assert!(home.asked("reset").is_empty() && home.asked("claimable").is_empty());
    assert!(!home.offered());
    assert!(home
        .http
        .requests()
        .iter()
        .any(|asked| asked.url.contains(requests::intake("end_sessions"))));

    let second = home.reset(true, true).await;

    assert!(second.is_ok_and(|one| one.entry.link.is_some()));
    assert_eq!(home.asked("suspend"), ["9"]);
    assert_eq!(home.asked("reset"), ["9"]);
    assert_eq!(home.asked("claimable"), ["9"]);
    assert!(home.offered());
}

/// A service that answers and does not take what it is handed keeps a new way in from being
/// made as well.
#[tokio::test]
async fn a_lost_phone_is_kept_out_where_the_offer_is_not_taken() {
    let home = Home::new(
        "lost-untaken",
        Lifecycle::Running,
        vec![(
            media::declining("apply_invitations"),
            vec![media::refusing()],
        )],
    );

    let (code, named) = told(home.reset(true, true).await);

    assert_eq!(code, "REISSUE-7");
    assert!(named.contains(&STARTS_IT.to_owned()), "{named:?}");
    assert_eq!(home.asked("suspend"), ["9"]);
    assert!(home.asked("reset").is_empty() && !home.offered());
}

/// A media server that does not switch the account off is never said to have done it, and the
/// offer it may still be claimed by is left on record.
#[tokio::test]
async fn an_account_that_stays_on_is_not_called_switched_off() {
    let home = Home::new(
        "lost-still-on",
        Lifecycle::Running,
        vec![
            (media::declining("page"), vec![Answer::Silent]),
            (media::identity("suspend"), vec![media::refusing()]),
        ],
    );
    home.offering();

    let (code, named) = told(home.reset(true, true).await);

    assert_eq!(code, "REISSUE-8");
    assert_eq!(named.last().map(String::as_str), Some(FINISHES_IT));
    assert!(home.offered());
}

/// Before it is agreed to nothing is switched off, and the command that does it all the same is
/// named beside the one that starts the service.
#[tokio::test]
async fn keeping_a_lost_phone_out_is_named_before_it_is_agreed_to() {
    let home = Home::new(
        "lost-down-asked",
        Lifecycle::Running,
        vec![(media::declining("page"), vec![Answer::Silent])],
    );

    let (code, named) = told(home.reset(true, false).await);

    assert_eq!(code, "INVITE-18");
    assert_eq!(named, [STARTS_IT, FINISHES_IT]);
    assert!(home.asked("suspend").is_empty() && home.asked("reset").is_empty());
}

/// An ordinary reset changes nothing while the service is down, and names what starts it.
#[tokio::test]
async fn an_ordinary_reset_changes_nothing_while_nothing_answers_invitations() {
    let home = Home::new(
        "not-lost-down",
        Lifecycle::Running,
        vec![(media::declining("page"), vec![Answer::Silent])],
    );
    home.offering();

    let (code, named) = told(home.reset(false, true).await);

    assert_eq!(code, "INVITE-18");
    assert_eq!(named, [STARTS_IT]);
    assert!(home.asked("suspend").is_empty() && home.asked("reset").is_empty());
    assert!(home.offered());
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
