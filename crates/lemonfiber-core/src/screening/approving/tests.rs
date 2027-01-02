use std::sync::Arc;

use lemonfiber_contract::wire::Kind as Refused;
use lemonfiber_fixtures::http::{Answer, Fake as Transport};

use super::a_code;
use crate::app::{Ctx, Outcome, Shown, Viewing};
use crate::journal::Kind;
use crate::model::ApprovalReport;
use crate::screening::viewed;
use crate::test_support::{media, moved_household};

/// A code shaped like the one a device's own app shows.
const SHOWN: &str = "482913";

/// A code a device shows in letters and digits.
const SPELLED: &str = "QK7RZ2";

/// The media server answering `approve_code` with `answer`, holding Ada and Bea.
fn approving(answer: Answer) -> Arc<Transport> {
    Transport::by_path(vec![
        (media::serve("approve_code"), answer),
        (
            media::identity("household"),
            media::answered(&[
                media::member("a7f3", "Ada", true),
                media::member("b8e4", "Bea", true),
            ]),
        ),
    ])
}

/// A household over `transport` whose machine keeps a journal.
fn ctx_over(transport: &Arc<Transport>, tag: &str) -> Ctx {
    let mut ctx = moved_household(&format!("approving-{tag}"), Arc::clone(transport));
    ctx.settings.stack_dir = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(std::path::Path::parent)
        .map(|dir| dir.join("stack"));
    ctx
}

fn approve(member: &str, code: &str) -> Viewing {
    Viewing::ApproveDevice {
        member: member.to_owned(),
        code: Shown(code.to_owned()),
    }
}

async fn refusal(ctx: &Ctx, asked: Viewing) -> Option<String> {
    viewed(ctx, asked)
        .await
        .err()
        .map(|problem| problem.code.to_string())
}

fn journaled(ctx: &Ctx) -> Vec<(String, Kind)> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .map(|change| (change.target.clone(), change.kind.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn journal_file(ctx: &Ctx) -> String {
    crate::app::targets::layout(ctx)
        .and_then(|paths| std::fs::read(paths.journal()).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_code_is_approved_for_the_asking_members_own_account_alone() {
    let transport = approving(media::answered(&true));
    let ctx = ctx_over(&transport, "approved");

    let answered = viewed(&ctx, approve("Ada", SHOWN)).await;

    assert!(
        matches!(
            answered,
            Ok(Outcome::Approved(ApprovalReport {
                approved: true,
                rehearsed: false,
            }))
        ),
        "{answered:?}"
    );
    assert_eq!(
        media::served(&transport.requests(), "approve_code"),
        vec![serde_json::json!({ "member": "a7f3", "code": SHOWN })]
    );
}

#[tokio::test]
async fn an_approval_is_journaled_naming_the_member_and_never_the_code() {
    let transport = approving(media::answered(&true));
    let ctx = ctx_over(&transport, "journaled");

    let _ = viewed(&ctx, approve("Ada", SHOWN)).await;

    assert_eq!(
        journaled(&ctx),
        vec![(
            "a7f3".to_owned(),
            Kind::DeviceApproved {
                member: "Ada".to_owned(),
            }
        )]
    );
    let written = journal_file(&ctx);
    assert!(!written.is_empty());
    assert!(!written.contains(SHOWN), "{written}");
}

#[tokio::test]
async fn a_code_the_server_did_not_approve_is_refused_with_one_code_and_journals_nothing() {
    let transport = approving(media::answered(&false));
    let ctx = ctx_over(&transport, "unapproved");

    assert_eq!(
        refusal(&ctx, approve("Ada", SHOWN)).await.as_deref(),
        Some("PLAY-22")
    );
    assert!(journaled(&ctx).is_empty());
}

#[tokio::test]
async fn a_code_shaped_like_nothing_a_device_shows_is_refused_as_unapproved_unasked() {
    let transport = approving(media::answered(&true));
    let ctx = ctx_over(&transport, "unshaped");

    for unshaped in ["", "48 29", "48&userId=b8e4", "../x", &"9".repeat(33)] {
        assert_eq!(
            refusal(&ctx, approve("Ada", unshaped)).await.as_deref(),
            Some("PLAY-22"),
            "{unshaped}"
        );
    }
    assert!(media::served(&transport.requests(), "approve_code").is_empty());
}

#[test]
fn a_code_is_one_to_thirty_two_letters_and_digits() {
    assert!(a_code("1"));
    assert!(a_code("aB3"));
    assert!(a_code(&"9".repeat(32)));
    assert!(!a_code(""));
    assert!(!a_code(&"9".repeat(33)));
    assert!(!a_code("12-34"));
    assert!(!a_code("１２３"));
}

#[tokio::test]
async fn a_server_that_cannot_approve_a_code_is_refused_as_such() {
    let transport = approving(media::refused(Refused::Unsupported));
    let ctx = ctx_over(&transport, "unsupported");

    assert_eq!(
        refusal(&ctx, approve("Ada", SHOWN)).await.as_deref(),
        Some("PLAY-23")
    );
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_refused_as_silent() {
    let transport = approving(media::refused(Refused::Unavailable));
    let ctx = ctx_over(&transport, "silent");

    assert_eq!(
        refusal(&ctx, approve("Ada", SHOWN)).await.as_deref(),
        Some("PLAY-5")
    );
}

/// What Jellyfin answers a code it holds no record of and a code it approved already
/// alike.
const JELLYFIN_FAILS: &str = "HTTP 500: Error processing request.";

/// A server failing, as its adapter refuses it in `words` of its own.
fn failing(words: &str) -> Answer {
    let refusal =
        lemonfiber_contract::wire::Refusal::new(Refused::Refused, words).in_its_own_words();
    Answer::served(
        Refused::Refused.status(),
        lemonfiber_contract::wire::PROBLEM,
        serde_json::to_string(&refusal).unwrap_or_default(),
    )
}

#[tokio::test]
async fn a_server_that_fails_tells_the_operator_its_words_and_the_member_none() {
    let transport = approving(failing(JELLYFIN_FAILS));
    let ctx = ctx_over(&transport, "failing");

    let problem = viewed(&ctx, approve("Ada", SHOWN)).await.err();
    let detail = problem
        .as_deref()
        .and_then(|problem| problem.detail.clone())
        .unwrap_or_default();
    let spoken = problem.as_deref().map(lemonfiber_error::household::spoken);

    assert_eq!(
        problem.as_deref().map(|problem| problem.code.to_string()),
        Some("PLAY-5".to_owned())
    );
    assert!(detail.contains(JELLYFIN_FAILS), "{detail}");
    assert_eq!(
        spoken.map(|spoken| (spoken.code.to_string(), spoken.detail)),
        Some(("PLAY-5".to_owned(), None))
    );
    assert!(journaled(&ctx).is_empty());
}

#[tokio::test]
async fn a_server_failing_with_the_code_in_its_words_never_tells_the_code() {
    let transport = approving(failing(&format!("HTTP 500: no request {SHOWN} pending")));
    let ctx = ctx_over(&transport, "failing-saying");

    let detail = viewed(&ctx, approve("Ada", SHOWN))
        .await
        .err()
        .and_then(|problem| problem.detail)
        .unwrap_or_default();

    assert!(
        !detail.contains(SHOWN) && detail.contains("no request (the code, not shown) pending"),
        "{detail}"
    );
}

#[tokio::test]
async fn a_server_saying_the_code_in_another_case_never_tells_it_either() {
    let echoed = SPELLED.to_ascii_lowercase();
    let transport = approving(failing(&format!("HTTP 500: no request {echoed} pending")));
    let ctx = ctx_over(&transport, "failing-lowered");

    let detail = viewed(&ctx, approve("Ada", SPELLED))
        .await
        .err()
        .and_then(|problem| problem.detail)
        .unwrap_or_default();

    assert!(
        !detail.to_ascii_lowercase().contains(&echoed)
            && detail.contains("no request (the code, not shown) pending"),
        "{detail}"
    );
}

#[tokio::test]
async fn somebody_outside_the_household_is_refused_before_a_code_is_asked() {
    let transport = approving(media::answered(&true));
    let ctx = ctx_over(&transport, "stranger");

    assert_eq!(
        refusal(&ctx, approve("Cy", SHOWN)).await.as_deref(),
        Some("PLAY-7")
    );
    assert!(media::served(&transport.requests(), "approve_code").is_empty());
}

#[tokio::test]
async fn a_member_past_the_codes_a_period_allows_waits_and_other_members_do_not() {
    let transport = approving(media::answered(&false));
    let ctx = ctx_over(&transport, "limited");

    for _ in 0..10 {
        assert_eq!(
            refusal(&ctx, approve("Ada", SHOWN)).await.as_deref(),
            Some("PLAY-22")
        );
    }
    let held = viewed(&ctx, approve("Ada", SHOWN)).await.err();

    assert_eq!(
        held.as_ref()
            .map(|problem| problem.code.to_string())
            .as_deref(),
        Some("PLAY-24")
    );
    assert!(
        held.and_then(|problem| problem.retry_after)
            .is_some_and(|seconds| seconds > 0)
    );
    assert_eq!(
        media::served(&transport.requests(), "approve_code").len(),
        10
    );
    assert_eq!(
        refusal(&ctx, approve("Bea", SHOWN)).await.as_deref(),
        Some("PLAY-22")
    );
}

#[tokio::test]
async fn a_rehearsed_approval_asks_nothing_counts_nothing_and_journals_nothing() {
    let transport = approving(media::answered(&true));
    let mut ctx = ctx_over(&transport, "rehearsed");
    ctx.dry_run = true;

    for _ in 0..11 {
        assert!(matches!(
            viewed(&ctx, approve("Ada", SHOWN)).await,
            Ok(Outcome::Approved(ApprovalReport {
                approved: false,
                rehearsed: true,
            }))
        ));
    }
    assert!(media::served(&transport.requests(), "approve_code").is_empty());
    assert!(journaled(&ctx).is_empty());
}

#[tokio::test]
async fn a_device_let_in_where_nothing_keeps_a_journal_is_said_as_done_and_unrecorded() {
    let transport = approving(media::answered(&true));
    let ctx = moved_household("approving-unjournaled", Arc::clone(&transport));

    let refused = refusal(&ctx, approve("Ada", SHOWN)).await;

    assert_eq!(
        refused.as_deref(),
        Some(crate::error::codes::undo::CANNOT_SUCCEED.as_str())
    );
    assert_eq!(
        media::served(&transport.requests(), "approve_code").len(),
        1
    );
}
