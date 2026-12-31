//! Taking somebody out of the household, driven from outside the crate.
//!
//! What an unconfirmed run says is the whole of what a confirmed one does, so most of
//! these assert the *unconfirmed* answer: if it were an estimate rather than a reading,
//! the confirmation it asks for would be worth nothing.
//!
//! Driven through `dispatch` as every surface reaches it, because the app layer is
//! compiled twice — once with its in-crate tests and once as the library these binaries
//! link — and a path exercised from only one leaves the other counted as never run.

use std::sync::Arc;

use crate::common::household::{recorded_admin, stack_without};
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_core::app::{dispatch, Allowance, Command, Ctx, Inviting, Outcome};
use lemonfiber_core::config::Settings;
use lemonfiber_core::model::{HouseholdRemoval, Revoked};
use lemonfiber_core::ports::http::{Http as _, Request};
use lemonfiber_core::ports::service::{HouseholdRequest, MediaStatus, Member, RequestStatus};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::media::Kind;
use lemonfiber_testing::requests::{self, REQUESTS};
use lemonfiber_testing::{media, Holds as _};

/// The household: the owner, who administers the server, and one ordinary member.
fn household() -> Vec<Member> {
    let mut owner = media::member("1", "owner", true);
    owner.access.administrator = true;
    vec![owner, media::member("9", "ana", true)]
}

/// The media server's half: holding [`household`], and answering a withdrawal with
/// `withdrawing`.
fn the_media_server(withdrawing: Answer) -> Vec<(&'static str, Vec<Answer>)> {
    vec![
        (
            media::identity("household"),
            vec![media::answered(&household())],
        ),
        (media::identity("withdraw"), vec![withdrawing]),
    ]
}

/// Where each account was taken from, in the order it was: the media server's, and the
/// request service's.
fn taken_from(sent: &[Request]) -> Vec<&'static str> {
    sent.iter()
        .filter_map(|request| {
            if request.url.ends_with(media::identity("withdraw")) {
                Some("media server")
            } else if request.url.ends_with(requests::intake("remove_member")) {
                Some("request service")
            } else {
                None
            }
        })
        .collect()
}

/// One request, made by somebody shown as `member` and filed under `member_id` where it is.
fn made_by(member: &str, member_id: Option<&str>) -> HouseholdRequest {
    HouseholdRequest {
        id: 0,
        made: None,
        member: member.to_owned(),
        member_id: member_id.map(str::to_owned),
        kind: Some(Kind::Movies),
        title_id: None,
        item: None,
        arrived: None,
        shelf_id: None,
        request_status: Some(RequestStatus::Approved),
        media_status: Some(MediaStatus::Processing),
    }
}

/// Two requests from Ana and one from somebody else, so the count is hers and not the
/// household's: one filed under her name alone, one under her id whatever name it
/// shows, and one showing her name under somebody else's id.
fn household_requests() -> Vec<HouseholdRequest> {
    vec![
        made_by("ana", None),
        made_by("Annie", Some("9")),
        made_by("Ana", Some("5")),
    ]
}

/// The account the request service files Ana under.
const HER_ACCOUNT: &str = "7";

/// The request service's half: taking lemonfiber's key as `signed`, holding `held`,
/// answering who Ana is with `lookup`, and giving her account up with `gone`.
fn the_request_service(
    signed: Answer,
    held: &[HouseholdRequest],
    lookup: Answer,
    gone: Answer,
) -> Vec<(&'static str, Vec<Answer>)> {
    vec![
        (requests::intake("answers"), vec![signed]),
        (
            requests::intake("requests"),
            vec![requests::answered(&held)],
        ),
        (requests::intake("member_for"), vec![lookup]),
        (requests::intake("remove_member"), vec![gone]),
    ]
}

/// Everything answering: the media server holds the household, and the request service
/// holds Ana's requests and answers who she is with `lookup` and gives her account up
/// with `gone`.
fn answering_with(lookup: Answer, gone: Answer) -> Arc<Fake> {
    let mut routes = the_media_server(media::taken());
    routes.extend(the_request_service(
        requests::taken(),
        &household_requests(),
        lookup,
        gone,
    ));
    media::keeping(Fake::by_path_in_turn(routes))
}

/// Ana's account, as the request service answers who she is.
fn hers() -> Answer {
    requests::answered(&Some(HER_ACCOUNT))
}

/// The ordinary case: the request service knows them and gives the account up.
fn answering() -> Arc<Fake> {
    answering_with(hers(), requests::taken())
}

/// A context over the shipped stack, with the media server and the request service moved
/// into their plugins and up, and a password recorded.
fn context(env: &std::path::Path, http: Arc<Fake>) -> Ctx {
    let stack = crate::common::household::stack_beside(env);
    let mut ctx = context_on(env, http, Source::External(stack.leaked())).holding(stack);
    ctx.seams.engine = Arc::new(media::running().alongside(REQUESTS.running()));
    REQUESTS.keyed_in(media::keyed_in(ctx))
}

/// Remove somebody the way a surface does: read what it costs, then answer the offer that
/// reading printed. A reading that is refused is answered with an offer it never made.
async fn confirmed(ctx: &Ctx, name: &str) -> Result<Outcome, Box<lemonfiber_core::error::Problem>> {
    let offer = match dispatch(
        Command::Remove {
            name: name.to_owned(),
            agreement: None,
        },
        ctx,
    )
    .await
    {
        Ok(Outcome::Removal(report)) => report.offer,
        _ => "00000000-00000000-00000000".to_owned(),
    };
    dispatch(
        Command::Remove {
            name: name.to_owned(),
            agreement: Some(offer),
        },
        ctx,
    )
    .await
}

/// Ask to remove somebody, and hand back what was said and what was sent.
async fn removing(
    scratch: &str,
    name: &str,
    confirm: bool,
    http: Arc<Fake>,
) -> Option<HouseholdRemoval> {
    let env = recorded_admin(scratch);
    let ctx = context(&env, http);
    let said = if confirm {
        confirmed(&ctx, name).await
    } else {
        dispatch(
            Command::Remove {
                name: name.to_owned(),
                agreement: None,
            },
            &ctx,
        )
        .await
    };
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    match said.ok() {
        Some(Outcome::Removal(report)) => Some(report),
        _ => None,
    }
}

/// The cost is read before anything is written, and nothing is written.
///
/// The count is **hers**, not the household's: three requests exist and two are Ana's,
/// matched without regard to how the request service capitalised her name.
#[tokio::test]
async fn what_it_costs_is_said_without_removing_anybody() {
    let http = answering();
    let said = removing("preview", "ana", false, http.clone()).await;

    let report = said.unwrap_or_else(|| unreachable!("an unconfirmed removal still answers"));
    assert!(!report.confirmed);
    assert_eq!(report.requests, 2, "the count was not hers alone");
    assert!(report.asks_through_the_request_service);
    assert_eq!(report.revoked, Revoked::Nothing);
    assert_eq!(
        report.watch_history,
        "Their watch history goes with the account, and cannot be got back."
    );

    assert!(
        taken_from(&http.requests()).is_empty(),
        "an unconfirmed removal deleted something"
    );
}

#[tokio::test]
async fn an_answer_to_a_reading_that_has_moved_is_refused_naming_what_moved() {
    let http = answering();
    let env = recorded_admin("moved");
    let ctx = context(&env, http.clone());
    let reading = dispatch(
        Command::Remove {
            name: "ana".to_owned(),
            agreement: None,
        },
        &ctx,
    )
    .await;
    let Ok(Outcome::Removal(read)) = reading else {
        unreachable!("an unconfirmed removal answers")
    };
    let moved = read
        .offer
        .split('-')
        .enumerate()
        .map(|(at, part)| if at == 1 { "ffffffff" } else { part })
        .collect::<Vec<_>>()
        .join("-");

    let refused = dispatch(
        Command::Remove {
            name: "ana".to_owned(),
            agreement: Some(moved),
        },
        &ctx,
    )
    .await
    .err();
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));

    assert_eq!(
        refused.as_ref().map(|problem| problem.code.as_str()),
        Some("REMOVE-7")
    );
    assert!(refused
        .as_ref()
        .is_some_and(|problem| problem.meaning.contains("their requests")
            && !problem.meaning.contains("their account")));
    assert!(
        taken_from(&http.requests()).is_empty(),
        "a moved answer removed somebody"
    );
}

/// Confirmed, it revokes in both places — the media server first.
///
/// The order is the claim: the request service authenticates *through* the media server,
/// so taking that one first means a failure afterwards leaves an account nobody can sign
/// in to rather than somebody who can still watch.
#[tokio::test]
async fn confirmed_it_revokes_in_both_places_and_the_media_server_first() {
    let http = answering();
    let said = removing("confirmed", "ana", true, http.clone()).await;

    let report = said.unwrap_or_else(|| unreachable!("a confirmed removal answers"));
    assert!(report.confirmed);
    assert_eq!(report.revoked, Revoked::Everywhere);
    assert_eq!(
        report.watch_history,
        "Their watch history went with the account, and cannot be got back."
    );

    let sent = http.requests();
    assert_eq!(
        taken_from(&sent),
        ["media server", "request service"],
        "both accounts were not taken, or the request service was asked first"
    );
    assert_eq!(media::asked_about(&sent, "withdraw"), ["9"]);
    assert_eq!(
        requests::told::<String>(&sent, "remove_member", "id"),
        [HER_ACCOUNT]
    );
}

/// Somebody the request service never heard of costs nothing there, and is not a failure.
#[tokio::test]
async fn somebody_who_never_asked_for_anything_has_nothing_to_revoke_there() {
    let http = answering_with(requests::answered(&None::<String>), requests::taken());
    let said = removing("never-asked", "ana", true, http.clone()).await;

    let report = said.unwrap_or_else(|| unreachable!("a confirmed removal answers"));
    assert!(!report.asks_through_the_request_service);
    assert_eq!(
        report.revoked,
        Revoked::Everywhere,
        "an account that was never there was reported as one left behind"
    );
    assert_eq!(
        taken_from(&http.requests()),
        ["media server"],
        "the request service was asked to remove an account it does not hold"
    );
}

/// A request service that would not say what it holds is not reported as emptied.
///
/// It may hold an account for them, so the removal went as far as the media server and
/// no further as far as anybody can tell — which is the middle state, not the whole one.
#[tokio::test]
async fn a_request_service_that_would_not_say_is_not_reported_as_revoked() {
    let http = answering_with(requests::unavailable(), requests::taken());
    let said = removing("unread", "ana", true, http).await;

    let report = said.unwrap_or_else(|| unreachable!("a confirmed removal answers"));
    assert_eq!(
        report.revoked,
        Revoked::MediaServerOnly,
        "a service nobody could ask was reported as having nothing left"
    );
}

/// A request service that will not give the account up leaves it, and says so.
#[tokio::test]
async fn an_account_the_request_service_keeps_is_reported_rather_than_claimed_gone() {
    let http = answering_with(hers(), requests::unavailable());
    let said = removing("kept", "ana", true, http).await;

    let report = said.unwrap_or_else(|| unreachable!("a confirmed removal answers"));
    assert_eq!(report.revoked, Revoked::MediaServerOnly);
    assert!(report.watch_history.contains("went with the account"));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.contains("still holds an account")),
        "{report:?}"
    );
}

/// The account this program signs in as is refused, by this program.
///
/// The media server refuses it too, but with a `400` where another administrator remains
/// and a `500` where it is the last account — neither of which is a sentence anybody can
/// act on, and both of which would arrive after the operator had already confirmed.
#[tokio::test]
async fn the_account_that_runs_the_server_is_refused_here_rather_than_by_the_server() {
    let http = answering();
    let env = recorded_admin("owner");
    let ctx = context(&env, http.clone());

    let refused = confirmed(&ctx, "owner").await;

    assert!(
        refused.is_err(),
        "the account running the server was removed"
    );
    assert!(
        taken_from(&http.requests()).is_empty(),
        "it was refused only after asking the server to do it"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// Nobody by that name is a refusal that names what to do, not an empty removal.
#[tokio::test]
async fn nobody_by_that_name_is_refused_rather_than_removed_silently() {
    let http = answering();
    let env = recorded_admin("nobody");
    let ctx = context(&env, http.clone());

    let refused = confirmed(&ctx, "  ").await;
    assert!(refused.is_err(), "a blank name removed somebody");

    let missing = confirmed(&ctx, "nobody-here").await;
    assert!(missing.is_err(), "a name nobody holds removed somebody");
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// The name is matched the way the media server matches it: without regard to case.
#[tokio::test]
async fn the_name_is_matched_however_it_is_capitalised() {
    let http = answering();
    let said = removing("cased", "ANA", false, http).await;

    assert!(
        said.is_some_and(|report| report.name == "ana"),
        "the account was not found, or was reported under the typed spelling"
    );
}

/// What a browser is handed, which is the core's promise rather than the terminal's.
///
/// A removal that serialised under the wrong name would still print correctly at a
/// prompt, so the envelope is asserted here and not left to the surface that renders it.
#[tokio::test]
async fn a_removal_serialises_under_its_own_name() {
    let env = recorded_admin("json");
    let ctx = context(&env, answering());

    let json = dispatch(
        Command::Remove {
            name: "ana".to_owned(),
            agreement: None,
        },
        &ctx,
    )
    .await
    .ok()
    .and_then(|outcome| outcome.envelope().to_json())
    .unwrap_or_default();

    assert!(json.contains(r#""kind":"removal""#), "{json}");
    assert!(json.contains("ana"), "{json}");
    // The figure the operator is deciding on has to survive the boundary.
    assert!(json.contains(r#""requests":2"#), "{json}");
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A context over a stack the caller chose.
fn context_on(env: &std::path::Path, http: Arc<Fake>, stack: Source) -> Ctx {
    lemonfiber_testing::a_context()
        .engine(Arc::new(media::running()))
        .clock(Arc::new(lemonfiber_adapters::System))
        .over(stack)
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .build()
        .with_http(http)
}

/// A stack that cannot be read is an error rather than an empty household.
///
/// Nothing is removed and nothing is claimed about who is here: a manifest that will
/// not parse says nothing about the household, and reporting nobody would be a claim.
#[tokio::test]
async fn a_stack_that_cannot_be_read_removes_nobody() {
    let env = recorded_admin("unreadable-stack");
    let ctx = context_on(
        &env,
        answering(),
        Source::External(std::path::Path::new("/lemonfiber/no/such/stack")),
    );

    let refused = confirmed(&ctx, "ana").await;

    assert!(refused.is_err(), "an unreadable stack removed somebody");
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A stack with no media server has no household to remove anybody from.
#[tokio::test]
async fn a_stack_with_no_media_server_has_nobody_to_remove() {
    let env = recorded_admin("no-server");
    let stack = stack_without("jellyfin", "server");
    let ctx = context_on(&env, answering(), Source::External(stack.leaked()));

    let refused = confirmed(&ctx, "ana").await;

    assert!(
        refused.is_err(),
        "a stack with no media server removed somebody"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A stack with no request service costs nothing there, and asks it nothing.
#[tokio::test]
async fn a_stack_with_no_request_service_counts_nothing_and_asks_nothing() {
    let env = recorded_admin("no-asking");
    let http = answering();
    let stack = stack_without("seerr", "asking");
    let ctx = media::keyed_in(context_on(
        &env,
        http.clone(),
        Source::External(stack.leaked()),
    ));

    let said = confirmed(&ctx, "ana").await;

    let Some(Outcome::Removal(report)) = said.ok() else {
        unreachable!("a stack with no request service still removes the account")
    };
    assert_eq!(
        report.requests, 0,
        "requests were counted with nothing to count them from"
    );
    assert!(!report.asks_through_the_request_service);
    assert_eq!(report.revoked, Revoked::Everywhere);
    assert!(
        !http
            .requests()
            .iter()
            .any(|request| request.url.contains(intake::CAPABILITY)),
        "a stack with no request service was asked something"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A media server that will not say who it holds removes nobody.
#[tokio::test]
async fn a_media_server_that_will_not_say_who_is_here_removes_nobody() {
    let env = recorded_admin("unreadable");
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("household"),
            vec![Answer::reply(200, "not json")],
        ),
        ("", vec![Answer::reply(200, "[]")]),
    ]);
    let ctx = context(&env, http);

    let refused = confirmed(&ctx, "ana").await;

    assert!(refused.is_err(), "an unreadable household removed somebody");
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A media server that refuses the removal says so, and the request service is left.
#[tokio::test]
async fn a_media_server_that_refuses_the_removal_leaves_the_other_account_alone() {
    let env = recorded_admin("refused");
    let mut routes = the_media_server(media::refusing());
    routes.extend(the_request_service(
        requests::taken(),
        &[],
        hers(),
        requests::taken(),
    ));
    let http = media::keeping(Fake::by_path_in_turn(routes));
    let ctx = context(&env, http.clone());

    let refused = confirmed(&ctx, "ana").await;

    assert!(refused.is_err(), "a refused removal was reported as done");
    assert_eq!(
        taken_from(&http.requests()),
        ["media server", "media server"],
        "the request service's account was taken although the media server's was not"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// Somebody is said to be removed once the media server holds them no more: one lost once is
/// removed at a second try, and one that stays is never said to be gone.
#[tokio::test]
async fn somebody_is_removed_once_the_media_server_holds_them_no_more() {
    for (tag, times, removed) in [("lost-once", 1, true), ("lost-always", 9, false)] {
        let env = recorded_admin(tag);
        let http = media::losing(answering(), "withdraw", times);
        let ctx = context(&env, http.clone());

        let said = confirmed(&ctx, "ana").await;

        let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
        assert_eq!(said.is_ok(), removed, "{tag}");
        assert_eq!(media::asked_about(&http.requests(), "withdraw"), ["9", "9"]);
    }
}

/// Where the household cannot be read after a removal, that is said not to be known and nothing is
/// taken from the request service. The same command finishes it, also once the media server holds
/// them no more, and only then is nobody by that name left.
#[tokio::test]
async fn a_removal_that_could_not_be_read_back_is_finished_by_the_same_command() {
    let env = recorded_admin("unread-after");
    let server = answering();
    let refusing = Fake::always(media::refusing());
    let unread = std::sync::atomic::AtomicBool::new(false);
    let reading = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let again = Arc::clone(&reading);
    let http = Fake::handing(move |request| {
        use std::sync::atomic::Ordering::SeqCst;
        if request.url.ends_with(media::identity("withdraw")) {
            unread.store(true, SeqCst);
        }
        let refuses = unread.load(SeqCst)
            && !again.load(SeqCst)
            && request.url.ends_with(media::identity("household"));
        let answering = Arc::clone(if refuses { &refusing } else { &server });
        Box::pin(async move { answering.send(&request).await })
    });
    let mut ctx = context(&env, http.clone());
    ctx.settings.household_host = Some("192.168.1.20".to_owned());

    let refused = confirmed(&ctx, "ana").await.err();
    let before = taken_from(&http.requests()).contains(&"request service");
    reading.store(true, std::sync::atomic::Ordering::SeqCst);
    let noted = match dispatch(Command::Household { member: None }, &ctx).await {
        Ok(Outcome::Household(report)) => report.noted,
        _ => Vec::new(),
    };
    let inviting = dispatch(
        Command::Invite(Inviting {
            name: "Ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await
    .err();
    let finished = confirmed(&ctx, "ana").await.ok();
    let after = taken_from(&http.requests()).contains(&"request service");
    let left = confirmed(&ctx, "ana").await.err();

    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    assert!(refused.is_some_and(|problem| problem.summary.contains("is not known")));
    assert!(!before, "the request service was asked before it was known");
    assert!(
        noted
            .iter()
            .any(|note| note.starts_with("taking ana out")
                && note.ends_with("lemonfiber remove ana")),
        "{noted:?}"
    );
    let inviting = inviting.unwrap_or_else(|| unreachable!("an invitation waits for it"));
    assert_eq!(inviting.code.as_str(), "INVITE-23");
    assert_eq!(
        inviting
            .remedies
            .first()
            .and_then(|remedy| remedy.detail.as_deref()),
        Some("lemonfiber remove ana")
    );
    let Some(Outcome::Removal(report)) = finished else {
        unreachable!("the same command finishes it");
    };
    assert_eq!(report.revoked, Revoked::Everywhere);
    assert!(after, "what was left at the request service stayed");
    assert_eq!(
        left.map(|problem| problem.code.as_str().to_owned()),
        Some("REMOVE-4".to_owned())
    );
}

/// An account the request service would not give up is taken by the same command, as its finding
/// says.
#[tokio::test]
async fn what_the_request_service_kept_is_taken_by_the_same_command() {
    let env = recorded_admin("kept-there");
    let mut routes = vec![(
        requests::intake("remove_member"),
        vec![requests::refusing(), requests::taken()],
    )];
    routes.extend(the_media_server(media::taken()));
    routes.extend(the_request_service(
        requests::taken(),
        &[],
        hers(),
        requests::taken(),
    ));
    let ctx = context(&env, media::keeping(Fake::by_path_in_turn(routes)));

    let mut came_to = Vec::new();
    for _ in 0..2 {
        if let Ok(Outcome::Removal(report)) = confirmed(&ctx, "ana").await {
            came_to.push(report.revoked);
        }
    }

    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    assert_eq!(came_to, [Revoked::MediaServerOnly, Revoked::Everywhere]);
}

/// A request service that will not say what it holds is said, not guessed at.
///
/// Both ways it can fail to say — refusing lemonfiber's key, and refusing the lookup —
/// reach the same place, and neither may read as "they have no account there".
#[tokio::test]
async fn a_request_service_that_will_not_say_what_it_holds_is_reported() {
    for (tag, signed, lookup) in [
        ("no-session", requests::unavailable(), hers()),
        ("no-lookup", requests::taken(), requests::refusing()),
    ] {
        let env = recorded_admin(tag);
        let mut routes = the_media_server(media::taken());
        routes.extend(the_request_service(signed, &[], lookup, requests::taken()));
        let http = media::keeping(Fake::by_path_in_turn(routes));
        let ctx = context(&env, http);

        let said = dispatch(
            Command::Remove {
                name: "ana".to_owned(),
                agreement: None,
            },
            &ctx,
        )
        .await;

        let Some(Outcome::Removal(report)) = said.ok() else {
            unreachable!("a request service that will not answer does not stop the reading")
        };
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.contains("could not be asked what it holds")),
            "{tag}: {report:?}"
        );
        assert!(
            !report.asks_through_the_request_service,
            "{tag}: a service that would not say was read as holding nothing"
        );
        let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    }
}

/// What is kept to tell somebody is let go of once they are removed, and a reading of
/// what removing them costs lets go of nothing.
#[tokio::test]
async fn somebody_removed_is_let_go_of_and_only_once_they_are() {
    let env = recorded_admin("let-go");
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = context(&env, answering()).with_narrator(heard.clone());

    let _ = dispatch(
        Command::Remove {
            name: "ana".to_owned(),
            agreement: None,
        },
        &ctx,
    )
    .await;
    assert!(heard.removals().is_empty(), "a reading let somebody go");

    let _ = confirmed(&ctx, "ana").await;
    assert_eq!(heard.removals(), ["9"]);
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// Confirmed, the sessions the core opened on their account are ended under the ids it
/// kept for them, and those ids forgotten; nobody else's grant is touched.
#[tokio::test]
async fn somebody_removed_has_the_sessions_the_core_opened_for_them_ended_and_forgotten() {
    let env = recorded_admin("grants-ended");
    let grants = env.with_file_name("grants.json");
    let _ = std::fs::write(
        &grants,
        serde_json::json!({
            "9": { "renewed": "2020-01-01", "signed_in_as": ["0a"] },
            "1": { "renewed": "2020-01-01", "signed_in_as": ["0c"] },
        })
        .to_string(),
    );
    let mut routes = the_media_server(media::taken());
    routes.push((media::serve("sign_out"), vec![media::taken()]));
    routes.extend(the_request_service(
        requests::taken(),
        &household_requests(),
        hers(),
        requests::taken(),
    ));
    let http = media::keeping(Fake::by_path_in_turn(routes));
    let ctx = context(&env, http.clone());

    let _ = confirmed(&ctx, "ana").await;
    let ended: Vec<serde_json::Value> = media::served(&http.requests(), "sign_out")
        .iter()
        .filter_map(|asked| asked.get("device").cloned())
        .collect();
    let left: serde_json::Value = std::fs::read_to_string(&grants)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    assert_eq!(ended, ["0a"]);
    assert_eq!(left.get("9"), None);
    assert_eq!(
        left.pointer("/1/signed_in_as"),
        Some(&serde_json::json!(["0c"]))
    );
}
