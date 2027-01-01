//! A reset for a lost device: everybody is signed out of the request service, which can end
//! no one person's sessions, once that is agreed to and never without starting it again.

use lemonfiber_contract::wire::Kind;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{Invitation, ResetSignedOut, SignedOutHow, SignedOutOf};
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_core::ports::http::Request;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_testing::{media, requests};

use crate::common::losing::Home;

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

/// Until it is agreed to, what it costs everybody is said and nothing is done.
#[tokio::test]
async fn what_it_costs_everybody_is_said_before_anything_is_done() {
    let ran = resetting("lost-asked", false, Lifecycle::Running, media::taken()).await;

    assert!(ran.invitation.as_ref().is_some_and(|one| one.rehearsed));
    assert!(ran.requests().is_some_and(|one| {
        one.said
            .contains("everybody in the household signs in there again")
            && one.how == SignedOutHow::NotKnown
            && one
                .said
                .contains("Where it cannot, a lost device stays signed in there")
    }));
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

/// A service that does not offer to end them is started again and said to keep a lost device
/// signed in, with no word that asking once more would help.
#[tokio::test]
async fn a_service_that_offers_no_ending_is_said_to_keep_the_device() {
    let unoffered = lemonfiber_testing::adapted::refused(Kind::Unsupported);
    let ran = resetting("lost-unoffered", true, Lifecycle::Running, unoffered).await;

    assert!(ran.at("stop").is_some() && ran.at("stop") < ran.at("up"));
    assert!(ran.requests().is_some_and(|one| {
        one.how == SignedOutHow::StillSignedIn
            && one.said.contains("does not sign anybody out when asked")
            && !one.said.contains("again")
    }));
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

/// A stop made on the way is not written down as lemonfiber's own: cut off before it is started
/// again, the service reads as one that is down, and `lemonfiber up` starts it as any other.
#[tokio::test]
async fn a_service_stopped_on_the_way_is_never_recorded_as_stopped_on_purpose() {
    let home = Home::new(
        "lost-cut-off",
        Lifecycle::Running,
        vec![(requests::intake("end_sessions"), vec![media::taken()])],
    );

    assert!(home.reset(true, true).await.is_ok());

    let stopped = home
        .runner
        .seen()
        .iter()
        .any(|argv| argv.iter().any(|said| said == "stop"));
    assert!(stopped, "{:?}", home.runner.seen());
    assert!(!home.env.with_file_name("halted.json").exists());
}

/// Every key made for somebody is revoked with their reset, for a lost device or not, in this
/// process or another: a program that holds one is let in no more, and that is said. A key of
/// somebody else's goes on, and a rehearsal revokes none.
#[tokio::test]
async fn a_reset_revokes_every_key_made_for_its_person() {
    for (tag, way) in [
        ("keys-reset", "reset"),
        ("keys-lost", "lost"),
        ("keys-elsewhere", "elsewhere"),
    ] {
        let members = [
            media::member("9", "ana", true),
            media::member("7", "bo", true),
        ];
        let home = Home::of(tag, Lifecycle::Running, Vec::new(), &members);
        let (hers, his) = (home.key("tv", "ana").await, home.key("den", "bo").await);
        assert!(home.admits(&hers).await && home.admits(&his).await, "{tag}");

        let would = home.reset(true, false).await;
        assert!(would.is_ok_and(|said| said.rehearsed), "{tag}");
        assert!(home.admits(&hers).await, "{tag}: a rehearsal revoked a key");

        let done = match way {
            "reset" => home.reset(false, false).await.map(Outcome::Invitation),
            "lost" => home.reset(true, true).await.map(Outcome::Invitation),
            _ => home.lost_elsewhere().await,
        };

        let Ok(Outcome::Invitation(done)) = done else {
            unreachable!("ana is reset: {done:?}")
        };
        let said = done
            .entry
            .signed_out
            .iter()
            .any(|one| one.said.contains("Every key made for them is revoked."));
        assert!(said, "{tag}: {:?}", done.entry.signed_out);
        assert!(!home.admits(&hers).await, "{tag}: a key outlived the reset");
        assert!(home.admits(&his).await, "{tag}: somebody else's key went");
    }
}

/// Where the keys cannot be read, a reset says that a program may still get in.
#[tokio::test]
async fn a_reset_that_could_not_revoke_the_keys_says_so() {
    let home = Home::new("keys-unread", Lifecycle::Running, Vec::new());
    let _ = home.key("tv", "ana").await;
    home.keys_unreadable();

    let done = home.reset(false, false).await;

    let said = done.map(|done| done.entry.signed_out).unwrap_or_default();
    assert!(
        said.iter().any(|one| one.place == SignedOutOf::Lemonfiber
            && one.how == SignedOutHow::StillSignedIn
            && one.said.contains("could not be revoked")),
        "{said:?}"
    );
}
