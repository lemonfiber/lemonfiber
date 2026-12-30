use lemonfiber_fixtures::http::{Answer, Fake};

use super::{told, would_hold, Linked};
use crate::ports::service::Allowed;
use crate::test_support::{a_context, beside_contracted_requests, CONTRACTED_REQUESTS_AT};

/// A stack with nothing to reach the request service with tells it nothing, and
/// says so as a thing not tried rather than a thing that failed.
///
/// Driven at `told` directly: reached through the whole command, the media
/// server's own reader refuses first for the same missing password, so the branch
/// this is about is never the one that answers.
///
/// Both halves say it, because both are about the same unreachable service: an
/// account it was never told about has nothing held on it either.
#[tokio::test]
async fn with_no_request_service_to_reach_nothing_is_tried() {
    let ctx = a_context().build();
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the shipped stack does not read");
    };
    assert!(
        !manifest.services.is_empty(),
        "the shipped stack declared no services, so this asserts nothing"
    );

    let said = told(&ctx, &manifest, &["1".to_owned()], Some("1")).await;

    assert_eq!(
        said.linked,
        Linked::NotTried,
        "a stack with nothing to sign in with reported a link that failed rather \
         than one nothing was tried on"
    );
    assert_eq!(said.requesting, Linked::NotTried);
}

/// What a request service speaking `request.intake` answers about the household.
fn intake() -> std::sync::Arc<Fake> {
    Fake::by_path(vec![
        ("/answers", Answer::reply(204, "")),
        ("/link_members", Answer::reply(204, "")),
        (
            "/requesting",
            Answer::reply(200, r#"{"id": "7", "approves_own": true}"#),
        ),
        ("/approval_first", Answer::reply(204, "")),
    ])
}

/// **A request service a plugin brings is told about the household over its contract.**
/// Every member is linked and the narrowed one held over `request.intake`, at the
/// plugin's own address, and nothing is asked as the bundled request service.
#[tokio::test]
async fn a_request_service_speaking_the_contract_is_told_over_it() {
    let http = intake();
    let ctx = beside_contracted_requests("invite", true, http.clone());
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack without its request service does not read");
    };

    let said = told(&ctx, &manifest, &["1".to_owned()], Some("1")).await;

    assert_eq!(said.linked, Linked::Made);
    assert_eq!(said.requesting, Linked::Made);
    let asked: Vec<(String, Option<String>)> = http
        .requests()
        .into_iter()
        .map(|one| (one.url, one.body))
        .collect();
    assert!(
        asked.iter().any(
            |(url, body)| *url == format!("{CONTRACTED_REQUESTS_AT}link_members")
                && body.as_deref().is_some_and(|body| body.contains("\"1\""))
        ),
        "{asked:?}"
    );
    assert!(
        asked
            .iter()
            .any(|(url, _)| *url == format!("{CONTRACTED_REQUESTS_AT}approval_first")),
        "{asked:?}"
    );
    assert!(
        asked
            .iter()
            .all(|(url, _)| url.starts_with(CONTRACTED_REQUESTS_AT)),
        "{asked:?}"
    );
}

/// What `told` answers for one member on a disk with no room, the request service answering
/// `asked_after` where it is asked after them and `held` where it is to hold them back, and
/// what it was asked.
async fn told_on_a_full_disk(
    tag: &str,
    asked_after: Answer,
    held: Answer,
) -> (super::Told, std::sync::Arc<Fake>, crate::app::Ctx) {
    let http = Fake::by_path(vec![
        ("/answers", Answer::reply(204, "")),
        ("/link_members", Answer::reply(204, "")),
        ("/requesting", asked_after),
        ("/may_ask", Answer::reply(200, r#"{"taken": 32}"#)),
        ("/hold_requests", held),
    ]);
    let mut ctx = beside_contracted_requests(tag, true, http.clone()).with_filesystem(
        std::sync::Arc::new(crate::test_support::SeedFs::keyed(None).with_facts(
            crate::ports::filesystem::StorageFacts {
                point: std::path::PathBuf::new(),
                kind: crate::ports::filesystem::FsKind::Linking("test".to_owned()),
                removable: false,
                available: 0,
                total: 4 * 1024 * 1024 * 1024 * 1024,
            },
        )),
    );
    ctx.settings.data_root = ctx
        .settings
        .env_file
        .as_ref()
        .and_then(|env| env.parent())
        .map(std::path::Path::to_path_buf);
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack without its request service does not read");
    };
    let said = told(&ctx, &manifest, &["1".to_owned()], None).await;
    (said, http, ctx)
}

/// What `ctx` keeps of who is held back.
fn kept_of(ctx: &crate::app::Ctx) -> String {
    ctx.settings
        .env_file
        .as_ref()
        .and_then(|env| std::fs::read_to_string(env.with_file_name("held-back.json")).ok())
        .unwrap_or_default()
}

/// The request service holding an account for the member, able to ask.
fn held_there() -> Answer {
    Answer::reply(200, r#"{"id": "7", "approves_own": true}"#)
}

/// Somebody invited while the disk has no room is held back like everybody else, and what
/// was taken is written down to be given back.
#[tokio::test]
async fn somebody_linked_while_the_disk_has_no_room_is_held_back() {
    let (said, http, ctx) = told_on_a_full_disk(
        "invite-full",
        held_there(),
        Answer::reply(200, r#"{"taken": 32}"#),
    )
    .await;

    assert_eq!(said.linked, Linked::Made);
    assert!(http.asked_for("/hold_requests"));
    let kept = kept_of(&ctx);
    assert!(kept.contains(r#""7":32"#), "{kept}");
}

/// A request service that would not hold them back, or would not say which account is
/// theirs, leaves the invitation standing.
#[tokio::test]
async fn somebody_who_could_not_be_held_back_is_linked_all_the_same() {
    let refused = || Answer::reply(500, "");
    for (tag, asked_after, asked_to_hold) in [
        ("invite-full-unheld", held_there(), true),
        ("invite-full-unread", refused(), false),
    ] {
        let (said, http, ctx) = told_on_a_full_disk(tag, asked_after, refused()).await;

        assert_eq!(said.linked, Linked::Made, "{tag}");
        assert_eq!(http.asked_for("/hold_requests"), asked_to_hold, "{tag}");
        assert_eq!(kept_of(&ctx).contains("32"), asked_to_hold, "{tag}");
    }
}

/// A request service speaking the contract that cannot be asked over it is told
/// nothing, and never as the bundled request service.
#[tokio::test]
async fn a_request_service_speaking_the_contract_without_its_key_is_told_nothing() {
    let http = intake();
    let ctx = beside_contracted_requests("invite-unkeyed", false, http.clone());
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack without its request service does not read");
    };

    let said = told(&ctx, &manifest, &["1".to_owned()], Some("1")).await;

    assert_eq!(said.linked, Linked::NotTried);
    assert_eq!(said.requesting, Linked::NotTried);
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// Somebody being narrowed, as the rehearsal is handed them.
fn narrowed() -> Allowed {
    Allowed {
        age_limit: Some(12),
        ..Allowed::default()
    }
}

/// A rehearsal says the request service would hold the narrowed one where it can be
/// asked, and asks it nothing.
#[tokio::test]
async fn a_rehearsal_would_hold_them_where_a_request_service_can_be_asked() {
    let http = intake();
    let ctx = beside_contracted_requests("invite-rehearsed", true, http.clone());
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack without its request service does not read");
    };

    assert_eq!(
        would_hold(&ctx, &manifest, Some(&narrowed())).await,
        Linked::Made
    );
    assert_eq!(would_hold(&ctx, &manifest, None).await, Linked::NotTried);
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A rehearsal on a stack whose request service cannot be asked says nothing would be
/// tried.
#[tokio::test]
async fn a_rehearsal_with_no_request_service_to_ask_tries_nothing() {
    let http = intake();
    let ctx = beside_contracted_requests("invite-rehearsed-unkeyed", false, http.clone());
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack without its request service does not read");
    };

    assert_eq!(
        would_hold(&ctx, &manifest, Some(&narrowed())).await,
        Linked::NotTried
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}
