use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::Ctx;
use lemonfiber_core::keys::Scope;
use lemonfiber_core::model::kind;
use tokio::time::Instant;

use super::{due, Reading, Theirs, PLAYING_EVERY, ROWS_EVERY};
use crate::admission::{Caller, Keyed};
use crate::events::live::Gathers;
use crate::read::table::{HELD, PLAYING, REQUESTS};

/// The member asking, by the id the media server files them under.
const ASKING: &str = "a7f3";

/// A world whose media server nobody can sign in to, so every reading is unread.
fn a_world() -> Arc<Ctx> {
    Arc::new(lemonfiber_testing::a_context().build())
}

fn a_member() -> Caller {
    Caller::Member(ASKING.to_owned())
}

/// The stream a member's caller is handed.
fn theirs(caller: &Caller) -> Theirs {
    let Some(theirs) = Theirs::for_member(a_world(), caller) else {
        unreachable!("a member's caller has a member's stream")
    };
    theirs
}

/// The kinds a gather said, in the order it said them.
fn kinds(said: &[crate::events::wire::Rendered]) -> Vec<&'static str> {
    said.iter().map(|one| one.kind().as_str()).collect()
}

/// Joining says all three of the member's own, and nothing of anybody else's: no
/// dashboard, no news, nothing the operator's stream carries.
#[tokio::test(start_paused = true)]
async fn joining_says_the_members_row_their_shelf_and_what_they_are_playing() {
    let theirs = theirs(&a_member());
    let said = theirs.gather(true).await;
    assert_eq!(
        kinds(&said),
        vec![
            kind::HOUSEHOLD.as_str(),
            kind::HELD.as_str(),
            kind::PLAYING.as_str()
        ]
    );
}

/// **Each is the member's own.** What is said names the member asking, because the
/// commands were narrowed by the decision every read takes.
#[tokio::test(start_paused = true)]
async fn what_is_said_is_narrowed_to_the_member() {
    let theirs = theirs(&a_member());
    for one in theirs.gather(true).await {
        let named = one.said().contains(ASKING);
        let whole_house = one.kind() == kind::PLAYING && one.said().contains(r#""member":"""#);
        assert!(
            named || one.kind() == kind::HOUSEHOLD,
            "{} was not narrowed to the member: {}",
            one.kind(),
            one.said()
        );
        assert!(!whole_house, "what is playing was read for the whole house");
    }
}

/// A key scoped to a member hears what that member hears.
#[tokio::test(start_paused = true)]
async fn a_member_key_hears_what_the_member_hears() {
    let keyed = Caller::Key(Keyed {
        name: "home-assistant".to_owned(),
        scope: Scope::Member {
            id: ASKING.to_owned(),
            name: "ana".to_owned(),
        },
    });
    let by_key = theirs(&keyed).gather(true).await;
    let by_session = theirs(&a_member()).gather(true).await;
    assert_eq!(kinds(&by_key), kinds(&by_session));
}

/// A caller who is not a member has no member's stream, rather than one carrying the
/// household's whole view the commands would answer as asked.
#[test]
fn a_caller_who_is_not_a_member_has_no_members_stream() {
    for caller in [Caller::Operator, Caller::Machine] {
        assert!(Theirs::for_member(a_world(), &caller).is_none());
    }
    assert!(
        Theirs::for_member(a_world(), &a_member()).is_some_and(|theirs| theirs.member() == ASKING)
    );
}

/// Between paces nothing is read again, and an answer that has not changed is not said
/// again when its pace comes round.
#[tokio::test(start_paused = true)]
async fn nothing_is_said_again_until_it_is_due_and_changed() {
    let theirs = theirs(&a_member());
    let _joined = theirs.gather(true).await;
    assert!(
        theirs.gather(false).await.is_empty(),
        "read again before it was due"
    );

    tokio::time::advance(PLAYING_EVERY).await;
    assert!(
        theirs.gather(false).await.is_empty(),
        "an unchanged reading was said again"
    );

    tokio::time::advance(ROWS_EVERY).await;
    assert!(theirs.gather(false).await.is_empty());
}

/// A pace comes round once its interval has passed, and at once when nothing was read.
#[test]
fn a_pace_comes_round_once_its_interval_has_passed() {
    let now = Instant::now();
    assert!(due(None, ROWS_EVERY, now));
    assert!(!due(Some(now), ROWS_EVERY, now));
    assert!(due(Some(now), ROWS_EVERY, now + ROWS_EVERY));
    assert!(!due(
        Some(now),
        ROWS_EVERY,
        now + ROWS_EVERY - Duration::from_millis(1)
    ));
}

/// A reading the stack could not make is said as unread by the code that stopped it,
/// never as an empty household, an empty shelf or a quiet house.
#[test]
fn an_unmade_reading_is_unread_by_the_code_that_stopped_it() {
    use lemonfiber_core::app::Outcome;
    use lemonfiber_error::codes::play::SERVER_SILENT;
    use lemonfiber_error::household::Obstacle;
    use lemonfiber_error::{Problem, Remedy};
    let problem = Problem::new(SERVER_SILENT, "silent", "silent", Remedy::new("wait"));
    let unread = vec![Obstacle::new(SERVER_SILENT, "silent")];
    assert!(
        matches!(Reading::Household.unread(&problem), Outcome::Household(report)
        if !report.available && report.findings == unread)
    );
    assert!(
        matches!(Reading::Held.unread(&problem), Outcome::Held(report)
        if !report.available && report.findings == unread)
    );
    assert!(
        matches!(Reading::Playing.unread(&problem), Outcome::Playing(report)
        if !report.available && report.findings == unread)
    );
}

/// A file of the operator's that stopped a reading is named to no member on their stream.
#[test]
fn a_reading_stopped_over_a_file_of_roots_names_none_to_a_member() {
    use lemonfiber_error::codes::config::LEFT_BY_ROOT;
    use lemonfiber_error::household::FAULT;
    use lemonfiber_error::{Problem, Remedy};
    let stopped = Problem::new(
        LEFT_BY_ROOT,
        "Your settings at /home/ada/.env could not be read, because it belongs to root",
        "Something run with sudo left it there.",
        Remedy::new("Give it back").with_detail("sudo chown -h 1000:1001 /home/ada/.env"),
    );
    for reading in [Reading::Household, Reading::Held, Reading::Playing] {
        let told = reading.unread(&stopped).for_household().outcome;
        let said = told.envelope().to_json().unwrap_or_default();
        assert!(said.contains(FAULT), "{said}");
        for operators in ["/home", "chown", "sudo", "root"] {
            assert!(!said.contains(operators), "{operators}: {said}");
        }
    }
}

/// A stack that cannot be read is said as each of the three unread, rather than as an
/// empty household, an empty shelf and a quiet house.
#[tokio::test(start_paused = true)]
async fn a_stack_that_cannot_be_read_is_said_as_each_reading_unread() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("theirs-unread");
    let env_file = Some(scratch.path().join(".env"));
    let unreadable = Arc::new(
        lemonfiber_testing::a_context()
            .settings(lemonfiber_core::config::Settings {
                env_file,
                ..lemonfiber_core::config::Settings::default()
            })
            .holding(scratch)
            .over(lemonfiber_testing::nowhere())
            .build(),
    );
    let Some(theirs) = Theirs::for_member(Arc::clone(&unreadable), &a_member()) else {
        unreachable!("a member's caller has a member's stream")
    };
    let said = theirs.gather(true).await;
    assert_eq!(said.len(), 3);
    let fault = lemonfiber_error::household::FAULT;
    assert!(
        said.iter().all(|one| one.said().contains(fault)),
        "a member was told something other than the household's words for a fault: {said:?}"
    );
    let untold = lemonfiber_error::household::UNTOLD;
    assert!(said.iter().all(|one| !one.said().contains(untold)));
    let raised = lemonfiber_core::app::conditions::load(&unreadable);
    for read in [REQUESTS, HELD, PLAYING] {
        let check = lemonfiber_core::app::member_faults::check(&format!("GET {read}"));
        assert!(
            raised
                .get(&check)
                .is_some_and(|condition| condition.cleared.is_none()),
            "{read} was told to the member alone"
        );
    }
}

/// Where nothing could tell the operator of what stopped their readings, a member is asked to.
#[tokio::test(start_paused = true)]
async fn a_member_is_asked_to_tell_the_operator_where_nothing_could() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("theirs-untold");
    let closed = scratch.path().join("conditions.json");
    assert!(std::fs::create_dir_all(&closed).is_ok());
    let settings = lemonfiber_core::config::Settings {
        env_file: Some(scratch.path().join(".env")),
        ..lemonfiber_core::config::Settings::default()
    };
    let unreadable = lemonfiber_testing::a_context()
        .settings(settings)
        .holding(scratch)
        .over(lemonfiber_testing::nowhere())
        .build();
    let Some(theirs) = Theirs::for_member(Arc::new(unreadable), &a_member()) else {
        unreachable!("a member's caller has a member's stream")
    };
    let said = theirs.gather(true).await;
    assert_eq!(said.len(), 3);
    for one in said {
        let said = one.said();
        assert!(said.contains(lemonfiber_error::household::UNTOLD), "{said}");
        assert!(!said.contains(lemonfiber_error::household::TOLD), "{said}");
    }
}

#[test]
fn every_reading_a_member_stream_makes_is_a_poll() {
    for reading in [Reading::Household, Reading::Held, Reading::Playing] {
        assert!(matches!(
            reading.theirs("a7f3").polled(),
            lemonfiber_core::app::Command::Surface(lemonfiber_core::app::Surfacing::Polled(_))
        ));
    }
}
