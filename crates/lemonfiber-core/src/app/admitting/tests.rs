use std::time::Duration;

use super::refused::{
    choose_first, claimed_already, no_session, not_open, not_the_password, not_waiting,
    reset_unfinished, short_choice, signs_in_by_password, too_many_codes, unanswered, unheard,
};
use super::Caller;
use super::REFUSALS;
use crate::error::codes::admit::{CLAIMED_ALREADY, CODE_NOT_WAITING, NOT_OPEN, NOT_THE_PASSWORD};
use crate::error::{Problem, Severity};

fn every() -> Vec<Problem> {
    [
        *Caller::not_yours(),
        *Caller::unconfirmed(),
        *not_the_password(),
        *Caller::held(Duration::from_secs(8)),
        *not_open(),
        *short_choice(),
        *not_waiting(),
        *too_many_codes(Duration::from_secs(8)),
        *signs_in_by_password(),
        *no_session(),
        *claimed_already(),
        *choose_first(),
        *unanswered(),
        *reset_unfinished(),
    ]
    .into()
}

#[test]
fn every_refusal_is_listed_once() {
    let codes: Vec<_> = every().iter().map(|problem| problem.code).collect();
    assert_eq!(codes, REFUSALS.to_vec());
}

#[test]
fn only_the_door_answers_unauthorized() {
    let unauthorized: Vec<_> = every()
        .iter()
        .filter(|problem| problem.status() == 401)
        .map(|problem| problem.code)
        .collect();
    assert_eq!(
        unauthorized,
        vec![
            NOT_THE_PASSWORD,
            NOT_OPEN,
            CODE_NOT_WAITING,
            CLAIMED_ALREADY
        ]
    );
}

#[test]
fn only_the_refusals_that_are_not_faults_are_warnings() {
    let warning: Vec<_> = every()
        .iter()
        .filter(|problem| problem.severity == Severity::Warning)
        .map(|problem| problem.code)
        .collect();
    assert_eq!(
        warning,
        vec![
            REFUSALS[0],
            REFUSALS[1],
            Caller::held(Duration::ZERO).code,
            too_many_codes(Duration::ZERO).code,
            unanswered().code,
        ]
    );
}

/// Whether nothing changed is said only where it is known.
#[test]
fn a_claim_nobody_answered_for_is_not_said_to_have_changed_nothing() {
    let (unanswered, unheard) = (unanswered(), unheard());

    assert_eq!(unanswered.code, unheard.code);
    assert!(format!("{unanswered:?}").contains("Nothing was changed"));
    assert!(!format!("{unheard:?}").contains("Nothing was changed"));
}

#[test]
fn a_wait_is_said_in_whole_seconds_never_less_than_one() {
    assert_eq!(
        Caller::held(Duration::from_millis(4_900)).retry_after,
        Some(4)
    );
    assert_eq!(Caller::held(Duration::ZERO).retry_after, Some(1));
    assert!(Caller::held(Duration::from_secs(64))
        .summary
        .contains("64 seconds"));
    assert_eq!(
        too_many_codes(Duration::from_secs(90)).retry_after,
        Some(90)
    );
}

#[test]
fn a_refusal_with_no_wait_says_none() {
    assert!(every()
        .iter()
        .filter(|problem| problem.status() != 429)
        .all(|problem| problem.retry_after.is_none()));
}

#[test]
fn what_a_request_carried_and_what_was_offered_are_debugged_without_their_secrets() {
    let carried = super::Carried {
        offered: Some("s3cr3t".to_owned()),
        arrived: None,
        woken: false,
    };
    let said = format!("{carried:?}");
    assert!(said.contains("withheld") && !said.contains("s3cr3t"));
    let offered = super::Offered {
        name: Some("ana".to_owned()),
        claim: Some("cl41m".to_owned()),
        peer: None,
    };
    let said = format!("{offered:?}");
    assert!(said.contains("claiming: true") && !said.contains("cl41m"));
}

#[tokio::test]
async fn a_session_is_debugged_without_its_secrets_and_woken_by_its_own_wake_alone() {
    use lemonfiber_fixtures::ports::Chance;

    let sessions = super::Sessions::default();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let who = super::Opened::Member(crate::ports::service::Signed {
        id: "ana".to_owned(),
        token: "media-server-token".to_owned(),
    });
    let admitted = sessions.opened(&Chance::turning(1), now, who).await;
    let said = format!("{admitted:?}");
    let (token, wake) = admitted
        .map(|one| (one.token, one.wake))
        .unwrap_or_default();

    assert!(!token.is_empty() && !wake.is_empty() && token != wake);
    assert!(said.contains("ana") && !said.contains(&token) && !said.contains(&wake));
    assert!(sessions.woken_for(&wake, now).await.is_some());
    assert!(sessions.woken_for(&wake[1..], now).await.is_none());
    assert!(sessions.woken_for(&format!("{wake}0"), now).await.is_none());
    assert!(sessions.woken_for(&token, now).await.is_none());
}

#[test]
fn a_code_to_sign_in_by_is_debugged_without_the_code_or_its_handle() {
    let code = super::SignInCode {
        code: Some("a-sign-in-code".to_owned()),
        approve_at: Some("https://example.com/link".to_owned()),
        lapses_at: crate::instant::Instant::EPOCH,
        waiting: "a-waiting-handle".to_owned(),
    };
    let debugged = format!("{code:?}");

    assert!(debugged.contains("example.com/link"));
    assert!(!debugged.contains("a-sign-in-code"));
    assert!(!debugged.contains("a-waiting-handle"));
}

/// While whoever left may be in the accounts a restore brought back still, nobody signs in on them.
#[tokio::test]
async fn nobody_signs_in_on_accounts_a_restore_is_not_done_with() {
    let vault = std::sync::Arc::new(crate::app::fixtures::FakeArchive::roomy());
    let ctx = crate::test_support::a_context().build();
    let ctx = crate::app::fixtures::keeping_apart(ctx, &vault);
    let at = ctx
        .archives
        .as_ref()
        .map(|kept| kept.paths.household_owed());
    assert!(at.is_some_and(|at| crate::config::store::write(&at, "{").is_ok()));

    assert!(super::household::opened(&ctx).await.is_none());
}
