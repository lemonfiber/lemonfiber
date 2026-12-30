//! What an invitation is refused over, and what it says when it is.

use super::*;
use crate::app::Inviting;
use crate::instant::Instant;

/// The record is read from further back than the window it is judged against.
///
/// The server answers with what happened *since* the moment it is given, and the
/// invitations worth finding are the ones already past their window. Read from the
/// same moment they are compared to and the answer holds only the ones still
/// standing, so nothing is ever found to withdraw — a sweep that runs, reports
/// nothing, and looks exactly like a stack with nothing to sweep.
///
/// The test above cannot catch that: the fake matches on path and hands back its
/// record whatever moment it is asked for, which a real server would not. So the
/// moment asked for is the thing to assert, rather than what came back.
#[tokio::test]
async fn the_record_is_read_from_further_back_than_the_window_it_judges() {
    let env = recorded_admin("window");
    let http = holding(&[], &[]);
    let recorded = std::sync::Arc::clone(&http);
    let ctx = offered_at(&env, http);

    let _ = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await;

    let judged = ctx.hours_ago(crate::invitation::HOURS_TO_CLAIM);
    let read_from = recorded
        .requests()
        .into_iter()
        .find(|request| asked_to(request, "when_invited"))
        .and_then(|request| {
            serde_json::from_str::<serde_json::Value>(request.body.as_deref()?).ok()
        })
        .and_then(|asked| asked.get("since")?.as_u64())
        .map(Instant::from_seconds);

    assert!(
        read_from.is_some_and(|from| from < judged),
        "the record was read from {read_from:?}, which is not further back than the \
         {judged} an invitation is judged against — so nothing past its window can be found"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// An invitation serialises under its own kind, for the surface that reads JSON.
#[tokio::test]
async fn an_invitation_serialises_under_its_own_kind() {
    let env = recorded_admin("json");
    let ctx = offered_at(&env, holding(&[], &[]));

    let json = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await
    .ok()
    .and_then(|outcome| outcome.envelope().to_json())
    .unwrap_or_default();

    assert!(json.contains("\"invitation\""), "{json}");
    assert!(json.contains("ana"), "{json}");
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A stack that cannot be read is reported rather than treated as empty.
#[tokio::test]
async fn offering_an_account_over_an_unreadable_stack_says_so() {
    let ctx = a_context()
        .over(Source::External(std::path::Path::new(
            "/lemonfiber/no/such/stack",
        )))
        .build()
        .with_http(Fake::silent());

    assert!(
        dispatch(
            Command::Invite(Inviting {
                name: "ana".to_owned(),
                allowance: Allowance::default(),
                confirm: true,
            }),
            &ctx,
        )
        .await
        .is_err(),
        "an unreadable stack was treated as one with no media server"
    );
}

/// An invitation the server refuses to take back is not reported as taken back.
///
/// The sweep reports what it did, not what it tried. An operator told an account
/// was withdrawn would stop expecting that person to appear.
#[tokio::test]
async fn an_invitation_the_server_will_not_withdraw_is_not_reported_as_withdrawn() {
    let env = recorded_admin("withdraw-refused");
    offered_long_ago(&env, "7");
    let mut routes = vec![
        (media::identity("withdraw"), vec![Answer::reply(500, "no")]),
        (media::identity("suspend"), vec![Answer::reply(500, "no")]),
    ];
    routes.extend(answering(
        &made_long_ago("7"),
        &[media::member("7", "bo", false)],
    ));
    let ctx = offered_at(&env, Fake::by_path_in_turn(routes));

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await;

    assert!(
        invited(&made).is_some_and(|report| report.withdrawn.is_empty()),
        "an account still standing was reported as taken back: {made:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A media server that refuses the account says so, rather than reporting one.
///
/// The sweep answering and the making failing are different halves: a sweep that
/// could not run is not a reason to refuse, and a refusal to make the account is.
#[tokio::test]
async fn a_media_server_that_refuses_the_account_is_reported() {
    let env = recorded_admin("refuses");
    let mut routes = vec![(
        media::identity("invite"),
        vec![Answer::reply(400, "name already taken")],
    )];
    routes.extend(answering(&[], &[]));
    let ctx = offered_at(&env, Fake::by_path_in_turn(routes));

    let refused = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await;

    assert!(refused.is_err(), "a refused account was reported as made");
    assert!(
        invited(&refused).is_none(),
        "a refusal carried an invitation anyway"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A sweep that cannot run does not stop the invitation the operator asked for.
///
/// The sweep is housekeeping riding along; refusing to invite somebody because
/// last week's invitations could not be counted would be the tail wagging the dog.
#[tokio::test]
async fn a_sweep_that_cannot_run_still_makes_the_invitation() {
    let env = recorded_admin("sweep-silent");
    let mut routes = vec![
        (media::identity("when_invited"), vec![Answer::Silent]),
        (media::identity("household"), vec![Answer::Silent]),
    ];
    routes.extend(answering(&[], &[]));
    let ctx = offered_at(&env, Fake::by_path_in_turn(routes));

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await;

    assert!(
        invited(&made).is_some_and(|report| report.withdrawn.is_empty()),
        "a sweep that could not run stopped the invitation: {made:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A stack with no media server has nothing to make an account on.
///
/// Built by taking the shipped stack and removing the one service an invitation
/// needs, so what is under test is the absence rather than a hand-written
/// manifest that might differ in some other way too.
#[tokio::test]
async fn offering_an_account_without_a_media_server_says_there_is_nowhere_to_make_one() {
    static WITHOUT: std::sync::OnceLock<lemonfiber_fixtures::scratch::Scratch> =
        std::sync::OnceLock::new();
    let dir = WITHOUT.get_or_init(|| {
        let to = lemonfiber_fixtures::scratch::Scratch::named("no-server");
        lemonfiber_fixtures::stack::manifest_without(&to, "jellyfin");
        to
    });
    let ctx = a_context()
        .over(Source::External(dir.path()))
        .build()
        .with_http(Fake::silent());

    let refused = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await;

    assert!(
        refused.is_err_and(|problem| problem.summary.contains("no media server")),
        "a stack with nothing to make an account on did not say so"
    );
}

/// A stack that contradicts itself refuses an invitation and a reset with what is wrong in
/// it, before anything is asked of the household.
#[tokio::test]
async fn a_stack_that_contradicts_itself_lets_nobody_in_and_says_what_is_wrong_in_it() {
    let invalid = Source::External(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/invalid"
    )));
    let http = Fake::silent();
    let ctx = a_context().over(invalid).build().with_http(http.clone());

    for command in [
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        Command::Reissue {
            name: "ana".to_owned(),
        },
    ] {
        let refused = dispatch(command, &ctx).await.err();

        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(crate::error::codes::stack::STACK_INVALID)
        );
        assert!(
            refused
                .and_then(|problem| problem.detail)
                .is_some_and(|detail| detail.contains("names profile telly")),
            "the refusal does not say what is wrong in the stack"
        );
    }
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A media server that cannot be asked over its contracts has nothing to make an account
/// with.
///
/// Refused before anything is attempted rather than after a call fails, so what comes
/// back names what is missing rather than a rejection.
#[tokio::test]
async fn offering_an_account_before_setup_is_refused_rather_than_attempted() {
    let ctx = a_context().build().with_http(Fake::silent());

    let refused = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
        }),
        &ctx,
    )
    .await;

    assert!(
        refused.is_err(),
        "an invitation was made on a media server nothing can ask"
    );
    assert!(invited(&refused).is_none(), "a refusal carried one anyway");
}
