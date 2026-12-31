//! An invitation carries the address that declines it, where the stack runs the decline
//! service, and the service is handed what it needs to act on it and nothing more.
//!
//! The token goes out once, in the address. What is written down in the offer record, and
//! what the service is handed, is its hash, so neither declines anybody.

use std::path::Path;
use std::sync::Arc;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{dispatch, Allowance, Command, Ctx, Inviting, Outcome, Reissuing};
use lemonfiber_core::config::Settings;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::MemberStanding;
use lemonfiber_core::ports::http::Request;
use lemonfiber_core::ports::service::{Dated, Declinable, Declined, Invitations, Member};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_sidecar::TokenHash;
use lemonfiber_testing::guards::{with_decline, Decline, PAGE};
use lemonfiber_testing::media;

/// The shipped stack with the decline service taken out, written under a scratch
/// directory named for `tag`.
fn stack_without_decline(tag: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let to = lemonfiber_fixtures::scratch::Scratch::named(&format!("undeclinable-{tag}"));
    lemonfiber_fixtures::stack::manifest_without(&to, "decline");
    to
}

/// The shipped stack, which runs the decline service, written under a scratch directory
/// named for `tag`.
fn stack_with_decline(tag: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let to = lemonfiber_fixtures::scratch::Scratch::named(&format!("declinable-{tag}"));
    lemonfiber_fixtures::stack::manifest_into(&to);
    to
}

/// Ana's account as the media server holds it: unclaimed, and switched off where
/// `disabled`.
fn ana(disabled: bool) -> Member {
    let mut ana = media::member("9", "ana", false);
    ana.access.disabled = disabled;
    ana
}

/// A media server holding `members`, making Ana's account when asked to invite her,
/// answering a switch-off with `suspending` and taking every other write, beside a
/// request service that takes whoever it is told about.
fn a_server_holding(members: &[Member], suspending: Answer) -> Arc<Fake> {
    let mut routes = vec![
        ("/auth/jellyfin", vec![Answer::reply(200, "{}")]),
        ("/user/import-from-jellyfin", vec![Answer::reply(201, "{}")]),
        (media::identity("suspend"), vec![suspending]),
    ];
    routes.extend(media::household(members, &ana(false), &[]));
    media::keeping(Fake::by_path_in_turn(routes))
}

/// A media server holding nobody, which takes the account it is given.
fn a_server_holding_nobody() -> Arc<Fake> {
    a_server_holding(&[], media::taken())
}

/// A decline service declining an invitation on [`PAGE`].
fn paging() -> Decline {
    Decline::default().paging(PAGE)
}

/// A context over `stack`, with the media server moved into its plugin and up, asked
/// over `http`, beside `decline` moved into its plugin where there is one.
fn over(env: &Path, stack: &'static Path, http: Arc<Fake>, decline: Option<&Arc<Decline>>) -> Ctx {
    let ctx = media::keyed_in(
        lemonfiber_testing::a_context()
            .over(Source::External(stack))
            .engine(Arc::new(media::running()))
            .clock(Arc::new(lemonfiber_adapters::System))
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http),
    );
    match decline {
        Some(decline) => with_decline(ctx, decline),
        None => ctx,
    }
}

fn context(env: &Path, stack: &'static Path, decline: Option<&Arc<Decline>>) -> Ctx {
    over(env, stack, a_server_holding_nobody(), decline)
}

/// The invitation `decline` was handed whose token is `token`'s hash, where it was handed
/// one.
fn handed(decline: &Decline, token: &str) -> Option<Declinable> {
    decline.invitations().and_then(|handed| {
        handed
            .invitations
            .into_iter()
            .find(|one| one.token == TokenHash::of(token).as_str())
    })
}

/// Whether `sent` asked the media server to switch Ana's account off.
fn switched_ana_off(sent: &[Request]) -> bool {
    media::asked_about(sent, "suspend").contains(&"9".to_owned())
}

async fn invited(ctx: &Ctx, confirm: bool) -> Option<lemonfiber_core::model::Invitation> {
    match dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm,
            with_code: false,
        }),
        ctx,
    )
    .await
    {
        Ok(Outcome::Invitation(invitation)) => Some(invitation),
        _ => None,
    }
}

fn gone(env: &Path, stack: &Path) {
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));
    let _ = std::fs::remove_dir_all(stack);
}

/// The secret of the personal link `invitation` carries.
fn secret(invitation: Option<&lemonfiber_core::model::Invitation>) -> Option<String> {
    let link = invitation?.entry.link.as_deref()?;
    link.strip_prefix("http://192.168.1.20:5056/decline/")
        .map(str::to_owned)
}

/// An invitation carries a link to the page the decline service serves, and the service is
/// handed that link's secret as a hash.
#[tokio::test]
async fn an_invitation_carries_the_link_that_answers_it() {
    let env = recorded_admin("declinable");
    let stack_dir = stack_with_decline("made");
    let stack = stack_dir.leaked();
    let decline = Arc::new(paging());
    let ctx = context(&env, stack, Some(&decline));

    let invitation = invited(&ctx, true).await;
    let token = secret(invitation.as_ref());
    let record =
        std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();
    gone(&env, stack);

    let Some(token) = token else {
        unreachable!("no link on the invitation: {invitation:?}");
    };
    assert_eq!(token.len(), 32, "a secret is 128 bits, in hexadecimal");
    let held = handed(&decline, &token);
    assert_eq!(
        held.as_ref()
            .map(|one| (one.account.as_str(), one.name.as_str())),
        Some(("9", "ana"))
    );
    assert!(held
        .as_ref()
        .is_some_and(|one| one.lapses > one.issued && !one.sealed.is_empty() && !one.code));
    assert!(decline
        .invitations()
        .is_some_and(|handed| handed.invitations.len() == 1));
    assert!(
        !record.contains(&token),
        "the offer record holds the token itself"
    );
    assert!(record.contains(TokenHash::of(&token).as_str()));
}

/// A rehearsal mints no secret, so it carries no link and hands the service nothing.
#[tokio::test]
async fn a_rehearsal_carries_no_link() {
    let env = recorded_admin("declinable-rehearsed");
    let stack_dir = stack_with_decline("rehearsed");
    let stack = stack_dir.leaked();
    let decline = Arc::new(paging());
    let ctx = context(&env, stack, Some(&decline));

    let invitation = invited(&ctx, false).await;
    gone(&env, stack);

    assert!(invitation.is_some_and(|one| one.rehearsed && one.entry.link.is_none()));
    assert!(decline.invitations().is_none());
}

/// Without a service that serves the page nobody could get in, so nobody is invited, not even
/// in a rehearsal, and what to install is named.
#[tokio::test]
async fn without_a_page_nobody_is_invited() {
    for confirm in [false, true] {
        let env = recorded_admin("undeclinable");
        let stack_dir = stack_without_decline("none");
        let stack = stack_dir.leaked();
        let http = a_server_holding_nobody();
        let ctx = over(&env, stack, http.clone(), None);

        let refused = dispatch(
            Command::Invite(Inviting {
                name: "ana".to_owned(),
                allowance: Allowance::default(),
                confirm,
                with_code: true,
            }),
            &ctx,
        )
        .await
        .err();
        gone(&env, stack);

        assert_eq!(
            refused.as_ref().map(|problem| problem.code.as_str()),
            Some("INVITE-13")
        );
        assert!(
            refused.is_some_and(|problem| problem.remedies.iter().any(|remedy| {
                remedy.detail.as_deref() == Some("lemonfiber plugin install decline")
            }))
        );
        assert!(media::asked(&http.requests(), "invite").is_empty());
    }
}

/// An offer out for ana, made an hour ago with `token`, and a decline service answering it
/// refused that offer where `refused`.
fn offered_and_maybe_refused(env: &Path, token: &str, refused: bool) -> Arc<Decline> {
    let now = jiff::Timestamp::now();
    let at = |hours: i64| {
        now.checked_add(jiff::SignedDuration::from_hours(hours))
            .map(|moment| moment.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_default()
    };
    let record = serde_json::json!({
        "9": {"offered": at(-1), "lapses": at(47), "claim": TokenHash::of(token).as_str()}
    });
    let _ = std::fs::write(
        env.with_file_name("invitations.json"),
        media::on_offer(&record),
    );
    let refusals = if refused {
        vec![Declined {
            token: TokenHash::of(token).as_str().to_owned(),
            account: "9".to_owned(),
            at: 1,
        }]
    } else {
        Vec::new()
    };
    Arc::new(paging().declining(refusals))
}

/// What the household read says ana stands as, what it found, and everything that was
/// sent, with the media server answering a switch-off with `suspending`.
async fn ana_stands(
    tag: &str,
    disabled: bool,
    refused: bool,
    suspending: Answer,
) -> (
    Option<MemberStanding>,
    Vec<String>,
    Vec<lemonfiber_core::ports::http::Request>,
) {
    ana_stands_in(tag, (disabled, refused, suspending), false).await
}

/// The same, in rehearsal where `rehearsing`.
async fn ana_stands_in(
    tag: &str,
    (disabled, refused, suspending): (bool, bool, Answer),
    rehearsing: bool,
) -> (
    Option<MemberStanding>,
    Vec<String>,
    Vec<lemonfiber_core::ports::http::Request>,
) {
    let env = recorded_admin(&format!("declined-{tag}"));
    let stack_dir = stack_with_decline(&format!("declined-{tag}"));
    let stack = stack_dir.leaked();
    let decline = offered_and_maybe_refused(&env, "ana-token", refused);
    let http = a_server_holding(&[ana(disabled)], suspending);
    let ctx = over(&env, stack, http.clone(), Some(&decline));
    let ctx = if rehearsing { ctx.rehearsing() } else { ctx };

    let said = dispatch(Command::Household { member: None }, &ctx).await;
    gone(&env, stack);

    let Ok(Outcome::Household(report)) = said else {
        return (None, Vec::new(), http.requests());
    };
    let standing = report
        .members
        .into_iter()
        .find(|member| member.name == "ana")
        .map(|member| member.standing);
    (standing, report.noted, http.requests())
}

/// An invitation the person declined reads as declined, apart from one that lapsed, and
/// nothing is written to an account the decline service already switched off.
#[tokio::test]
async fn a_declined_invitation_stands_as_declined() {
    let (standing, _, sent) = ana_stands("refused", true, true, media::taken()).await;

    assert_eq!(standing, Some(MemberStanding::Declined));
    assert!(!switched_ana_off(&sent));
}

/// A refusal recorded against an account still switched on is switched off on the read.
#[tokio::test]
async fn a_declined_account_still_switched_on_is_switched_off() {
    let (standing, findings, sent) = ana_stands("unenforced", false, true, media::taken()).await;

    assert_eq!(standing, Some(MemberStanding::Declined));
    assert!(switched_ana_off(&sent));
    assert!(
        !findings
            .iter()
            .any(|finding| finding.starts_with("ana declined their invitation")),
        "{findings:?}"
    );
}

/// A rehearsal switches nothing off: the account still stands as declined, and nothing
/// is written to the media server.
#[tokio::test]
async fn a_rehearsal_switches_no_declined_account_off() {
    let (standing, _, sent) = ana_stands_in("rehearsed", (false, true, media::taken()), true).await;

    assert_eq!(standing, Some(MemberStanding::Declined));
    assert!(!switched_ana_off(&sent));
}

/// A declined account the media server will not switch off is said among the findings,
/// because it can still be claimed.
#[tokio::test]
async fn a_declined_account_that_cannot_be_switched_off_is_said() {
    let (standing, findings, _) = ana_stands("unswitched", false, true, media::refusing()).await;

    assert_eq!(standing, Some(MemberStanding::Declined));
    assert!(
        findings
            .iter()
            .any(|finding| finding.starts_with("ana declined their invitation")),
        "{findings:?}"
    );
}

/// A declined account is switched off once the media server holds it so: one lost once is off at
/// a second try, and one that stays on is said to open still.
#[tokio::test]
async fn a_declined_account_is_off_once_the_media_server_holds_it_so() {
    for (tag, times, said) in [("lost-once", 1, false), ("lost-always", 9, true)] {
        let env = recorded_admin(&format!("declined-{tag}"));
        let stack_dir = stack_with_decline(&format!("declined-{tag}"));
        let stack = stack_dir.leaked();
        let decline = offered_and_maybe_refused(&env, "ana-token", true);
        let server = a_server_holding(&[ana(false)], media::taken());
        let http = media::losing(server, "suspend", times);
        let ctx = over(&env, stack, http.clone(), Some(&decline));

        let read = dispatch(Command::Household { member: None }, &ctx).await;
        gone(&env, stack);

        let Ok(Outcome::Household(report)) = read else {
            unreachable!("the household was read");
        };
        assert_eq!(
            media::asked_about(&http.requests(), "suspend"),
            ["9", "9"],
            "{tag}"
        );
        assert_eq!(
            report
                .noted
                .iter()
                .any(|note| note.starts_with("ana declined their invitation")
                    && note.ends_with("the account can still be opened")),
            said,
            "{tag}: {:?}",
            report.noted
        );
    }
}

/// Without a refusal, an offer out is an invitation, as it always was.
#[tokio::test]
async fn an_offer_nobody_refused_is_still_an_invitation() {
    let (standing, _, _) = ana_stands("unrefused", false, false, media::taken()).await;

    assert_eq!(standing, Some(MemberStanding::Invited));
}

/// An offer out for ana, made an hour ago with `token`, and a decline service handed it.
fn offered_with(env: &Path, token: &str) -> Arc<Decline> {
    let now = jiff::Timestamp::now();
    let at = |hours: i64| {
        now.checked_add(jiff::SignedDuration::from_hours(hours))
            .map(|moment| moment.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_default()
    };
    let record = serde_json::json!({
        "9": {"offered": at(-1), "lapses": at(47), "claim": TokenHash::of(token).as_str()}
    });
    let _ = std::fs::write(
        env.with_file_name("invitations.json"),
        media::on_offer(&record),
    );
    Arc::new(paging().handed(Invitations {
        claimed: None,
        invitations: vec![Declinable {
            token: TokenHash::of(token).as_str().to_owned(),
            account: "9".to_owned(),
            name: "ana".to_owned(),
            issued: 1,
            lapses: u64::MAX,
            sealed: "c2VhbGVk".to_owned(),
            code: false,
            keep: false,
        }],
        least: None,
    }))
}

/// Offering the same person again mints a new secret, and the service stops holding the old
/// one, so the link sent first opens nothing.
#[tokio::test]
async fn offering_again_replaces_the_secret_the_first_link_carried() {
    let env = recorded_admin("declinable-again");
    let stack_dir = stack_with_decline("again");
    let stack = stack_dir.leaked();
    let decline = offered_with(&env, "first-token");
    let ctx = over(
        &env,
        stack,
        a_server_holding(&[ana(false)], media::taken()),
        Some(&decline),
    );

    let again = invited(&ctx, true).await;
    gone(&env, stack);

    let token = secret(again.as_ref());
    assert!(
        again
            .as_ref()
            .is_some_and(|one| one.standing == lemonfiber_core::model::InvitationStanding::Waiting),
        "{again:?}"
    );
    assert!(decline.invitations().is_some());
    assert!(handed(&decline, "first-token").is_none());
    assert!(token.is_some_and(|token| handed(&decline, &token).is_some()));
}

/// Reissuing a declined account offers it again under a new secret, so the refusal of the old
/// one is no longer its standing.
#[tokio::test]
async fn reissuing_a_declined_account_offers_it_under_a_new_token() {
    let env = recorded_admin("declined-reissued");
    let stack_dir = stack_with_decline("reissued");
    let stack = stack_dir.leaked();
    let decline = offered_and_maybe_refused(&env, "ana-token", true);
    let ctx = over(
        &env,
        stack,
        a_server_holding(&[ana(true)], media::taken()),
        Some(&decline),
    );

    let reissued = match dispatch(
        Command::Reissue(Reissuing::at_the_terminal("ana".to_owned())),
        &ctx,
    )
    .await
    {
        Ok(Outcome::Invitation(invitation)) => Some(invitation),
        _ => None,
    };
    let offers: serde_json::Value = std::fs::read_to_string(env.with_file_name("invitations.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    gone(&env, stack);

    let token = secret(reissued.as_ref());
    assert!(token.is_some(), "{reissued:?}");
    let recorded = offers.pointer("/offers/9/claim");
    assert_eq!(
        recorded.and_then(serde_json::Value::as_str),
        token
            .as_deref()
            .map(|token| TokenHash::of(token).as_str().to_owned())
            .as_deref()
    );
    assert_ne!(
        recorded.and_then(serde_json::Value::as_str),
        Some(TokenHash::of("ana-token").as_str())
    );
}

/// A reset the service cannot be told of changes nothing: the password they had still works, and
/// what was on record of the account is put back.
#[tokio::test]
async fn a_reset_the_service_is_not_told_of_changes_nothing() {
    let env = recorded_admin("reset-untold");
    let stack_dir = stack_with_decline("reset-untold");
    let stack = stack_dir.leaked();
    let decline = Arc::new(paging().refusing(&["apply_invitations"]));
    let http = a_server_holding(&[media::member("9", "ana", true)], media::taken());
    let ctx = over(&env, stack, http.clone(), Some(&decline));

    let refused = dispatch(
        Command::Reissue(Reissuing::at_the_terminal("ana".to_owned())),
        &ctx,
    )
    .await
    .err();
    let kept = |name: &str| {
        std::fs::read_to_string(env.with_file_name(name))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .unwrap_or_default()
    };
    let (offers, accesses) = (kept("invitations.json"), kept("accesses.json"));
    gone(&env, stack);

    assert_eq!(
        refused.map(|problem| problem.code.as_str().to_owned()),
        Some("INVITE-15".to_owned())
    );
    assert!(media::asked(&http.requests(), "reset").is_empty());
    assert!(offers.pointer("/offers/9").is_none(), "{offers}");
    assert!(
        accesses.pointer("/accounts/9/reset").is_none(),
        "{accesses}"
    );
}

/// The decline key is listed, printed on a confirmed ask, and replaced in the order that
/// keeps a working key at every moment, all through the dispatcher.
#[tokio::test]
async fn the_decline_key_is_listed_shown_and_replaced() {
    let env = recorded_admin("decline-key-credentials");
    let stack_dir = stack_with_decline("key-credentials");
    let stack = stack_dir.leaked();
    let decline = Arc::new(Decline::holding("old", &[]));
    let filed = |keys: &[&str]| media::answered(&keys);
    let http = Fake::by_path_in_turn(vec![
        (
            media::serve("filed_as"),
            vec![
                filed(&["old"]),
                filed(&["old", "fresh"]),
                filed(&["old", "fresh"]),
            ],
        ),
        (media::serve("mint"), vec![media::answered(&"fresh")]),
        (media::serve("answers_to"), vec![media::taken()]),
        (media::serve("revoke"), vec![media::taken()]),
    ]);
    let ctx = over(&env, stack, http.clone(), Some(&decline));
    let asked = |asking| dispatch(Command::Credentials(asking), &ctx);

    let shown = match asked(lemonfiber_core::app::Asking::Reveal {
        credential: "Media server decline key".to_owned(),
        confirmed: true,
    })
    .await
    {
        Ok(Outcome::Credentials(inventory)) => inventory.revealed.and_then(|one| one.value),
        _ => None,
    };
    let rotated = match asked(lemonfiber_core::app::Asking::Rotate {
        credential: "decline/jellyfin.key".to_owned(),
        agreement: None,
    })
    .await
    {
        Ok(Outcome::Credentials(inventory)) => inventory.rotated.map(|one| one.settled),
        _ => None,
    };
    gone(&env, stack);

    assert_eq!(shown.as_deref(), Some("old"));
    assert!(
        matches!(
            rotated,
            Some(lemonfiber_core::credential::Settled::Replaced { .. })
        ),
        "{rotated:?}"
    );
    assert_eq!(decline.key().as_deref(), Some("fresh"));
    assert!(http.requests().iter().any(|asked| {
        asked.url.ends_with(media::serve("revoke"))
            && asked.body.as_deref() == Some(r#"{"key":"old"}"#)
    }));
}

/// The doctor reads the decline key's dates from the media server the stack runs, over its
/// contracts, and a key used only when it was made is explained.
#[tokio::test]
async fn the_doctor_dates_the_decline_key_from_the_media_server() {
    let env = recorded_admin("decline-key-doctor");
    let stack_dir = stack_with_decline("key-doctor");
    let stack = stack_dir.leaked();
    let http = Fake::by_path(vec![(
        media::serve("dated"),
        media::answered(&[Dated {
            created: Some(Instant::from_seconds(1_791_158_400)),
            last_used: Some(Instant::from_seconds(1_791_158_430)),
        }]),
    )]);
    let ctx = over(
        &env,
        stack,
        http.clone(),
        Some(&Arc::new(Decline::default())),
    );

    let report = lemonfiber_core::app::diagnose(
        &ctx,
        &lemonfiber_core::doctor::Narrowing::Check("services.decline-key".to_owned()),
        false,
    )
    .await
    .ok();

    let verdict = report
        .as_ref()
        .and_then(|read| read.findings.first())
        .map(|finding| &finding.verdict);
    assert!(
        matches!(verdict, Some(lemonfiber_core::doctor::Verdict::Pass { .. })),
        "{verdict:?}"
    );
    assert!(http
        .requests()
        .iter()
        .any(|asked| asked.url.ends_with(media::serve("dated"))));
}
