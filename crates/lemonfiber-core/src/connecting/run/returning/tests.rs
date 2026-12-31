use std::sync::Arc;

use lemonfiber_fixtures::support::Recording;
use serde_json::json;

use super::super::leaving::resumed;
use super::super::tests::{
    agreed, at, handed, holding_ours, kept, machine, ours, serving, told, who, ID,
};
use super::super::Candidate;
use crate::app::targets::connected::recorded;
use crate::app::{Ctx, Leaving, Owning};
use crate::error::codes::connect as codes;
use crate::error::Code;
use crate::model::ConnectionStanding;
use crate::ports::process::Output;
use crate::stack::compose::Action;

/// Leave the server under the offer that stands.
async fn left(ctx: &Ctx) -> Result<ConnectionStanding, Code> {
    let leaving = |agreement| {
        Owning::Disconnect(Leaving {
            agreement,
            ..Leaving::default()
        })
    };
    let offer = told(ctx, &leaving(None)).await?.agreement;
    told(ctx, &leaving(offer)).await.map(|one| one.standing)
}

/// Whether the record says that the server lemonfiber runs takes its place again.
fn returning(ctx: &Ctx) -> bool {
    matches!(recorded(ctx), Ok(Some(connected)) if connected.returning)
}

/// A runner under which nothing is started.
fn refusing() -> Arc<Recording> {
    let output = |status, stderr: &str| Output {
        status: Some(status),
        stdout: String::new(),
        stderr: stderr.to_owned(),
    };
    Arc::new(Recording::answering(Ok(output(0, ""))).but("up", output(1, "no room")))
}

/// Cut off where the containers were not exchanged, the adapter holds no password, and the
/// next wiring of the stack hands it over once the server lemonfiber runs answers.
#[tokio::test(start_paused = true)]
async fn a_way_back_that_did_not_start_hands_no_password_over_until_it_is_finished() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-unstarted", &http, &crate::test_support::egress::ran());
    let of_ours = holding_ours(&ctx);
    assert!(agreed(&ctx).await.is_ok());
    let mut stuck = ctx.clone();
    stuck.seams.runner = refusing();

    assert_eq!(left(&stuck).await, Err(codes::NOT_STANDING));

    assert!(returning(&ctx));
    assert_eq!(handed(&ctx), json!({ "server": ID }));
    let read = told(&ctx, &Owning::Read).await.map(|one| one.standing);
    assert_eq!(read, Ok(ConnectionStanding::Returning));

    http.from_now(at("who"), vec![ours()]);
    assert!(resumed(&ctx).await.is_ok());
    assert!(!kept(&ctx));
    assert_eq!(handed(&ctx), of_ours);
}

/// While the server that is left still answers, nothing is handed over, and nothing else is
/// connected in between.
#[tokio::test(start_paused = true)]
async fn no_password_is_handed_over_while_the_other_server_answers() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-theirs", &http, &crate::test_support::egress::ran());
    holding_ours(&ctx);
    assert!(agreed(&ctx).await.is_ok());

    assert_eq!(left(&ctx).await, Err(codes::OURS_NOT_BACK));

    assert!(returning(&ctx));
    assert_eq!(handed(&ctx), json!({ "server": ID }));
    let again = super::super::tests::connecting(None);
    assert_eq!(told(&ctx, &again).await.err(), Some(codes::OURS_NOT_BACK));
    assert!(resumed(&ctx.clone().rehearsing()).await.is_ok() && returning(&ctx));
}

/// What a wiring of the stack that began before hands over is refused, whichever way the
/// server changed meanwhile, and what it asks of the adapter it reached is not sent.
#[tokio::test(start_paused = true)]
async fn an_act_begun_for_one_server_hands_and_asks_nothing_of_the_other() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-stale", &http, &crate::test_support::egress::ran());
    holding_ours(&ctx);
    let before = Candidate::here(&ctx)
        .unwrap_or_else(|why| unreachable!("{}", why.summary))
        .server;
    let household = before.identifying(&ctx).await;
    let password = crate::test_support::a_password();
    assert!(agreed(&ctx).await.is_ok());

    assert!(before.hand_upstream(&ctx, &password).is_err());
    assert_eq!(handed(&ctx), json!({ "server": ID }));
    let sent = http.requests().len();
    let asked = match &household {
        Some(household) => household.household().await.map(drop),
        None => unreachable!("the adapter is reached"),
    };
    assert!(matches!(
        asked,
        Err(crate::ports::service::Failure::LeftToOperator { .. })
    ));
    assert_eq!(http.requests().len(), sent);

    let mut theirs = Candidate::here(&ctx)
        .unwrap_or_else(|why| unreachable!("{}", why.summary))
        .server;
    if let Some(operated) = &mut theirs.served.operated {
        operated.account = Some("lemonfiber-a1b2c3".to_owned());
    }
    http.from_now(at("who"), vec![ours()]);
    assert!(left(&ctx).await.is_ok());
    let of_ours = handed(&ctx);
    assert!(theirs.hand_upstream(&ctx, &password).is_err());
    assert_eq!(handed(&ctx), of_ours);
}

/// A password of lemonfiber's own server that is with the adapter all the same, as after a
/// restore of its files, is taken from it before anything is started.
#[tokio::test(start_paused = true)]
async fn nothing_starts_in_front_of_the_other_server_with_a_password_of_this_one() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-restored", &http, &crate::test_support::egress::ran());
    let of_ours = holding_ours(&ctx);
    assert!(agreed(&ctx).await.is_ok());
    let at = crate::test_support::media::key_at(&ctx)
        .map(|key| key.with_file_name(lemonfiber_contract::adapter::UPSTREAM_FILE))
        .unwrap_or_default();
    assert!(std::fs::write(at, of_ours.to_string()).is_ok());
    assert_eq!(handed(&ctx), of_ours);

    let start = Action::Start(Vec::new());
    assert!(crate::app::engine::before(&ctx, &start, &[]).is_ok());

    assert_eq!(handed(&ctx), json!({ "server": ID }));
}

/// A leave that waits for the server lemonfiber runs is said as that, and the same command
/// finishes it once the operator agrees to that.
#[tokio::test(start_paused = true)]
async fn disconnecting_again_finishes_a_leave_that_waits_for_the_stacks_own() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-again", &http, &crate::test_support::egress::ran());
    let of_ours = holding_ours(&ctx);
    assert!(agreed(&ctx).await.is_ok());
    assert_eq!(left(&ctx).await, Err(codes::OURS_NOT_BACK));

    let asked = Owning::Disconnect(Leaving::default());
    let read = told(&ctx, &asked).await;
    let standing = read.map(|one| (one.standing, one.agreement.is_some()));
    assert_eq!(standing, Ok((ConnectionStanding::Returning, true)));
    assert!(returning(&ctx), "nothing is done before the yes");
    let let_in = told(&ctx, &Owning::LetIn(None)).await.err();
    assert_eq!(let_in, Some(codes::OURS_NOT_BACK));

    http.from_now(at("who"), vec![ours()]);
    assert_eq!(left(&ctx).await, Ok(ConnectionStanding::None));
    assert!(!kept(&ctx));
    assert_eq!(handed(&ctx), of_ours);
}

/// A connection a backup puts back after it was ended hands nothing over and asks nobody for
/// anything, and the next wiring of the stack ends it.
#[tokio::test(start_paused = true)]
async fn a_connection_that_was_ended_and_is_put_back_is_ended_by_the_next_wiring() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-put-back", &http, &crate::test_support::egress::ran());
    let of_ours = holding_ours(&ctx);
    assert!(agreed(&ctx).await.is_ok());
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::CONNECTED);
    let at = at.unwrap_or_default();
    let stood = std::fs::read_to_string(&at).unwrap_or_default();
    assert!(!super::ended(&ctx));
    http.from_now(super::super::tests::at("who"), vec![ours()]);
    assert_eq!(left(&ctx).await, Ok(ConnectionStanding::None));
    assert!(super::ended(&ctx));

    assert!(std::fs::write(&at, stood).is_ok());
    assert!(super::not_brought_back(&ctx).is_ok());
    let read = told(&ctx, &Owning::Read).await.map(|one| one.standing);
    assert_eq!(read, Ok(ConnectionStanding::Returning));
    let start = Action::Start(Vec::new());
    assert!(crate::app::engine::before(&ctx, &start, &[]).is_ok());
    assert_eq!(handed(&ctx), json!({ "server": ID }));

    assert!(resumed(&ctx).await.is_ok());
    assert!(super::ended(&ctx));
    assert_eq!(handed(&ctx), of_ours);
}

/// A connection that did not come to stand goes on standing where another run was let in to it
/// meanwhile, and the account that run has there is not forgotten.
#[tokio::test(start_paused = true)]
async fn a_connection_another_run_was_let_in_to_is_not_taken_back() {
    let quiet = lemonfiber_fixtures::http::Answer::went_quiet("no answer");
    let http = serving(quiet, &[]);
    let ctx = machine("back-let-in", &http, &crate::test_support::egress::ran());
    holding_ours(&ctx);
    let account = crate::app::targets::connected::Account {
        name: "lemonfiber-a1b2c3".to_owned(),
        id: "ours".to_owned(),
    };
    let another_run = async {
        while !kept(&ctx) {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let made = super::super::changed(&ctx, &mut |connected| {
            connected.account = Some(account.clone());
        });
        assert!(made.is_ok());
        http.from_now(at("who"), vec![who("somebody-elses", true)]);
    };

    let (connected, ()) = tokio::join!(agreed(&ctx), another_run);

    assert_eq!(
        connected.map(|one| one.standing),
        Ok(ConnectionStanding::Connected)
    );
    let stands = recorded(&ctx).ok().flatten();
    assert!(!returning(&ctx));
    assert_eq!(stands.and_then(|one| one.account), Some(account));
    assert_eq!(handed(&ctx), json!({ "server": ID }));
}

/// One an account is being asked for in is not taken back either, and one that is as it was
/// seen is.
#[tokio::test(start_paused = true)]
async fn a_connection_is_taken_back_only_as_it_was_seen() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("back-as-seen", &http, &crate::test_support::egress::ran());
    let of_ours = holding_ours(&ctx);
    assert!(agreed(&ctx).await.is_ok());
    let candidate = Candidate::here(&ctx).unwrap_or_else(|why| unreachable!("{}", why.summary));
    let seen = || {
        let seen = recorded(&ctx).ok().flatten();
        seen.unwrap_or_else(|| unreachable!("one is connected"))
    };
    let before = seen();
    let begun = super::super::changed(&ctx, &mut |connected| {
        connected.letting_in.push("lemonfiber-a1b2c3".to_owned());
    });
    assert!(begun.is_ok());
    http.from_now(at("who"), vec![ours()]);

    assert!(super::left_as_seen(&ctx, &candidate, &before).await.is_ok());
    assert!(kept(&ctx) && !returning(&ctx));

    assert!(super::left_as_seen(&ctx, &candidate, &seen()).await.is_ok());
    assert!(!kept(&ctx));
    assert_eq!(handed(&ctx), of_ours);
}
